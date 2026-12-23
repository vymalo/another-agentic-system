//! The four procedures of a person's own model key, as methods of the application: the HTTP handlers call these
//! and nothing else. See [`ModelKeyService`](crate::ModelKeyService) for the rules.

use orch_core::UserId;
use orch_ports::{Clock, IdGen, Ports, Principal, SecretMaterial};

use super::App;
use crate::error::AppError;
use crate::model_keys::{ModelKeyRefusal, ModelKeyService, ModelKeyView};

impl<P: Ports> App<P> {
    /// Whether the deployment offers a person's own model key (`cloudAgents.ownKeys` is configured).
    pub fn model_keys_enabled(&self) -> bool {
        self.cfg.model_keys.is_some()
    }

    fn model_key_service(&self) -> Result<&ModelKeyService, AppError> {
        self.cfg
            .model_keys
            .as_ref()
            .ok_or_else(|| ModelKeyRefusal::Off.into())
    }

    /// `setMyModelKey`: sets, or replaces, the caller's key of `provider`. The key is written once and
    /// never answered.
    ///
    /// # Errors
    /// [`ModelKeyRefusal`] inside [`AppError::ModelKey`].
    pub async fn set_my_model_key(
        &self,
        who: &Principal,
        provider: &str,
        key: &SecretMaterial,
    ) -> Result<ModelKeyView, AppError> {
        let now = self.ports().clock().now();
        let entropy = self.ports().ids().new_token_bytes();
        self.model_key_service()?
            .set(who, provider, key, now, entropy)
            .await
    }

    /// `listMyModelKeyProviders`: every provider of the deployment with the caller's line of each.
    ///
    /// # Errors
    /// As [`set_my_model_key`](Self::set_my_model_key).
    pub async fn list_my_model_key_providers(
        &self,
        who: &Principal,
    ) -> Result<Vec<ModelKeyView>, AppError> {
        let service = self.model_key_service()?;
        // what the gateway learned since (a refused key, a last use) comes first; it never fails the list
        let now = self.ports().clock().now();
        let entropy = self.ports().ids().new_token_bytes();
        service.sync_status(&who.user, now, entropy).await;
        service.list(who).await
    }

    /// `deleteMyModelKey`: deletes the caller's key of `provider`; one that is not there is a success.
    ///
    /// # Errors
    /// As [`set_my_model_key`](Self::set_my_model_key).
    pub async fn delete_my_model_key(
        &self,
        who: &Principal,
        provider: &str,
    ) -> Result<(), AppError> {
        let now = self.ports().clock().now();
        let entropy = self.ports().ids().new_token_bytes();
        self.model_key_service()?
            .delete(who, provider, now, entropy)
            .await
    }

    /// `setMyModelKeyCap`: sets, or clears with `None`, the day's token cap of the caller's key.
    ///
    /// # Errors
    /// As [`set_my_model_key`](Self::set_my_model_key).
    pub async fn set_my_model_key_cap(
        &self,
        who: &Principal,
        provider: &str,
        daily_tokens: Option<u64>,
    ) -> Result<ModelKeyView, AppError> {
        let now = self.ports().clock().now();
        self.model_key_service()?
            .set_cap(who, provider, daily_tokens, now)
            .await
    }

    /// The `own.` models of the caller's ready keys, for a model picker. Empty when the deployment offers
    /// no own keys.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn my_own_models(&self, owner: &UserId) -> Result<Vec<String>, AppError> {
        match &self.cfg.model_keys {
            Some(service) => service.own_models(owner).await,
            None => Ok(Vec::new()),
        }
    }

    /// Erases a person's own model keys with the account: the vault, the gateway's memory, the rows and the trail.
    /// Answers how many rows and trail lines it removed. Nothing to do when the deployment offers no own keys,
    /// and a person who never had a key costs no call to the vault or the gateway.
    ///
    /// # Errors
    /// The failures of the vault and the store; the call can be repeated.
    pub(crate) async fn erase_model_keys_of(&self, user: &UserId) -> Result<u64, AppError> {
        match &self.cfg.model_keys {
            Some(service) => {
                let entropy = self.ports().ids().new_token_bytes();
                service.erase_person(user, entropy).await
            }
            None => {
                // The deployment turned `ownKeys` off, or never had it: nothing can reach the vault or the gateway. A
                // person who holds nothing there is erased here. One who holds a key, a debt, or once held a key (the
                // gateway keeps its token counts until it is told to forget) is not: the rows stay, so that the erase
                // finishes once the section is on again.
                let Some(stores) = &self.cfg.erase_stores else {
                    return Ok(0);
                };
                match stores.model_keys.erase_if_never_held(user).await? {
                    Some(erased) => Ok(erased),
                    None => {
                        tracing::error!(
                            "an account holds or once held model keys, and ownKeys is off: the erase stops and can be \
                             repeated once ownKeys is on again"
                        );
                        Err(ModelKeyRefusal::Unavailable.into())
                    }
                }
            }
        }
    }

    /// The tokens the gateway served on the person's own key in `month`, per own model: the one fact that prices
    /// tokens at zero. A gateway that cannot be asked gives none, so every line is then counted as platform usage.
    pub(crate) async fn served_on_own_key(
        &self,
        user: &UserId,
        month: orch_core::UsageMonth,
    ) -> std::collections::BTreeMap<String, u64> {
        let Some(service) = &self.cfg.model_keys else {
            return std::collections::BTreeMap::new();
        };
        match service.served_models(user, month).await {
            Ok(served) => served,
            Err(_) => {
                tracing::warn!("the gateway could not say what it served on a person's own key");
                std::collections::BTreeMap::new()
            }
        }
    }

    /// Whether `model` is an own model that `person`'s ready key lists. `false` when the deployment offers no own keys.
    ///
    /// # Errors
    /// The store's failures.
    pub(crate) async fn owns_model_of(
        &self,
        person: &UserId,
        model: &str,
    ) -> Result<bool, AppError> {
        match &self.cfg.model_keys {
            Some(service) => service.owns_model(person, model).await,
            None => Ok(false),
        }
    }

    /// A run of `run_person` on the Kombi `agent` whose model is an own model is the Kombi owner's alone: nothing
    /// falls back to the owner's key or to a platform model for another person's run. An agent that is no Kombi
    /// of the deployment's has nothing to check.
    ///
    /// # Errors
    /// [`ModelKeyRefusal::OwnerOnly`] inside [`AppError::ModelKey`], and the store's failures.
    pub(crate) async fn check_own_model_run(
        &self,
        run_person: &UserId,
        agent: &orch_core::AgentId,
    ) -> Result<(), AppError> {
        // which Kombi it is: from the rows alone where the process has them, else from the cloud agents service
        let found = match (&self.cfg.kombi_models, &self.cfg.cloud_agents) {
            (Some(rows), _) => rows.model_of(agent.as_str()).await?,
            (None, Some(agents)) => agents.kombi_of(agent.as_str()).await?,
            (None, None) => return Ok(()),
        };
        let Some((owner, model)) = found else {
            return Ok(());
        };
        if !orch_core::is_own_model(&model) {
            return Ok(());
        }
        // An own model with no key service in this process is refused, never skipped: nothing here can say the key is
        // still the owner's, and nothing falls back to a platform model.
        let Some(keys) = &self.cfg.model_keys else {
            tracing::error!(
                "a run on an own model reached a process that has no model key service: it is refused"
            );
            return Err(ModelKeyRefusal::Off.into());
        };
        keys.check_run(&model, run_person, &owner)?;
        // the owner's key must still list the model: a key that was deleted, refused or replaced by one that does not
        // list it leaves no own model to run on, and nothing falls back to a platform model
        if !keys.owns_model(&owner, &model).await? {
            return Err(ModelKeyRefusal::NotFound.into());
        }
        Ok(())
    }
}
