//! The four procedures of a person's own model key, as methods of the application: the HTTP handlers call these
//! and nothing else. See [`ModelKeyService`](crate::ModelKeyService) for the rules.

use orch_core::UserId;
use orch_ports::{Clock, Ports, Principal, SecretMaterial};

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
        self.model_key_service()?.set(who, provider, key, now).await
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
        self.model_key_service()?.delete(who, provider, now).await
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
}
