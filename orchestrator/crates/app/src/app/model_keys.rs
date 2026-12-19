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
        self.model_key_service()?.list(who).await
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

    /// The `own/` models of the caller's ready keys, for a model picker. Empty when the deployment offers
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
    /// Nothing to do when the deployment offers no own keys.
    ///
    /// # Errors
    /// The failures of the vault and the store; the call can be repeated.
    pub(crate) async fn erase_model_keys_of(&self, user: &UserId) -> Result<(), AppError> {
        match &self.cfg.model_keys {
            Some(service) => {
                let entropy = self.ports().ids().new_token_bytes();
                service.erase_person(user, entropy).await
            }
            None => Ok(()),
        }
    }

    /// The own model ids the gateway served on the person's key: the one fact that prices a line at zero. A
    /// gateway that cannot be asked gives none, so every line is then counted as platform usage.
    pub(crate) async fn served_on_own_key(
        &self,
        user: &UserId,
    ) -> std::collections::BTreeSet<String> {
        let Some(service) = &self.cfg.model_keys else {
            return std::collections::BTreeSet::new();
        };
        match service.served_models(user).await {
            Ok(served) => served,
            Err(_) => {
                tracing::warn!("the gateway could not say what it served on a person's own key");
                std::collections::BTreeSet::new()
            }
        }
    }

    /// A message to a Kombi whose model is an own model is the owner's alone: nothing falls back to the owner's
    /// key or to a platform model for another person's run.
    ///
    /// # Errors
    /// [`ModelKeyRefusal::OwnerOnly`] inside [`AppError::ModelKey`].
    pub(crate) async fn check_own_model_run(
        &self,
        sender: &UserId,
        thread: &orch_core::ThreadRecord,
    ) -> Result<(), AppError> {
        let (Some(keys), Some(agents)) = (&self.cfg.model_keys, &self.cfg.cloud_agents) else {
            return Ok(());
        };
        if sender == &thread.owner {
            return Ok(());
        }
        let Some(model) = agents
            .model_of(&thread.owner, thread.target.agent_id.as_str())
            .await?
        else {
            return Ok(());
        };
        keys.check_run(&model, sender, &thread.owner)?;
        Ok(())
    }
}
