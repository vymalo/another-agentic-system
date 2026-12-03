//! Native lifecycle operations over the Surface API.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use orch_core::{AccountId, AgentId};
use orch_ports::{
    AgentEndpoint, AgentKind, AgentOwner, AgentProvisioner, AgentState, BlockedReason,
    PlatformCredentials, PlatformCredentialsError, ProvisionError, ProvisionedAgent,
    ProvisionedRoute,
};
use reqwest::{Method, StatusCode};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    A2aDiscovery, AgentClient, AgentSnapshot, AgentState as RecordState, CurrentAgent,
    DiscoveryError, Error, Profile, expect,
};

const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// A provisioner scoped to a dedicated dac-plane tenant and its service principal.
/// The caller must supply an owner from the authenticated orchestrator flow.
pub struct DacPlaneProvisioner {
    client: AgentClient,
    discovery: A2aDiscovery,
    credentials: Arc<dyn PlatformCredentials>,
    profiles: BTreeMap<AgentKind, Profile>,
    ready_timeout: Duration,
}

#[derive(Deserialize)]
struct Records {
    agents: Vec<CurrentAgent>,
}

impl DacPlaneProvisioner {
    /// Compose the provisioner with the deployment's origins, credentials and kind profiles.
    /// A profile's name is replaced by the orchestrator's owner-and-kind name.
    pub fn new(
        client: AgentClient,
        discovery: A2aDiscovery,
        credentials: Arc<dyn PlatformCredentials>,
        profiles: BTreeMap<AgentKind, Profile>,
        ready_timeout: Duration,
    ) -> Self {
        Self {
            client,
            discovery,
            credentials,
            profiles,
            ready_timeout,
        }
    }

    async fn token(&self) -> Result<SecretString, ProvisionError> {
        let token = self.credentials.token().await.map_err(|err| match err {
            PlatformCredentialsError::Refused => ProvisionError::Refused,
            _ => ProvisionError::unavailable(err),
        })?;
        Ok(SecretString::from(token.expose().to_owned()))
    }

    async fn records(
        &self,
        name: &str,
    ) -> Result<(Option<CurrentAgent>, Option<Uuid>), ProvisionError> {
        let token = self.token().await?;
        let response = self
            .client
            .session(&token)
            .request(Method::GET, "")
            .send()
            .await
            .map_err(|err| api_error(err.into()))?;
        let page: Records = expect(response, StatusCode::OK)
            .map_err(api_error)?
            .json()
            .await
            .map_err(|err| api_error(err.into()))?;
        let mut active = None;
        let mut retired = None;
        for record in page
            .agents
            .into_iter()
            .filter(|r| r.revision.profile.name == name)
        {
            if record.revision.tenant_id != self.client.tenant {
                return Err(ProvisionError::Refused);
            }
            match record.state {
                RecordState::Retired if record.billing_account.is_some() => {
                    retired = Some(record.revision.agent_id)
                }
                RecordState::Retired => {}
                _ if active.is_some() || record.billing_account.is_none() => {
                    return Err(ProvisionError::Refused);
                }
                _ => active = Some(record),
            }
        }
        Ok((active, retired))
    }

    async fn snapshot(&self, record: CurrentAgent) -> Result<AgentSnapshot, ProvisionError> {
        let token = self.token().await?;
        let current = self
            .client
            .session(&token)
            .read(record.revision.agent_id)
            .await
            .map_err(api_error)?;
        if current.revision.tenant_id != self.client.tenant
            || current.revision.agent_id != record.revision.agent_id
            || current.revision.profile.name != record.revision.profile.name
            || current
                .billing_account
                .as_ref()
                .map(ExposeSecret::expose_secret)
                != record.billing_account.as_deref()
        {
            return Err(ProvisionError::Refused);
        }
        Ok(current)
    }

    async fn make_ready(
        &self,
        name: &str,
        profile: &Profile,
        account: &AccountId,
    ) -> Result<(), ProvisionError> {
        loop {
            let (record, last_retirement) = self.records(name).await?;
            let current = match record {
                Some(record) => self.snapshot(record).await?,
                None => {
                    let generation =
                        last_retirement.map_or_else(|| "initial".to_owned(), |id| id.to_string());
                    let key = format!("dac-create-{name}-{generation}");
                    let form = Profile {
                        name: name.to_owned(),
                        role: profile.role.clone(),
                        instructions: profile.instructions.clone(),
                        provider_id: profile.provider_id,
                        environment_provider_id: profile.environment_provider_id,
                    };
                    let token = self.token().await?;
                    let billing = SecretString::from(account.as_str().to_owned());
                    match self
                        .client
                        .session(&token)
                        .create_with_billing_account(&key, &form, &billing)
                        .await
                    {
                        Ok(_) => continue,
                        Err(Error::Status(StatusCode::UNPROCESSABLE_ENTITY)) => {
                            if self.records(name).await?.0.is_some() {
                                continue;
                            }
                            return Err(ProvisionError::Invalid);
                        }
                        Err(error) => return Err(api_error(error)),
                    }
                }
            };
            check_account(&current, account)?;
            match current.state {
                RecordState::Retired => continue,
                RecordState::Suspended => {
                    let token = self.token().await?;
                    let id = current.revision.agent_id;
                    let key = state_key("resume", &current)?;
                    match self
                        .client
                        .session(&token)
                        .resume(id, &current.etag, &key)
                        .await
                    {
                        Ok(_) => continue,
                        Err(Error::Status(StatusCode::PRECONDITION_FAILED)) => {
                            tokio::time::sleep(POLL_INTERVAL).await;
                            continue;
                        }
                        Err(error) => return Err(api_error(error)),
                    }
                }
                RecordState::Active => {}
            }
            if self.is_routable(&current).await? {
                return Ok(());
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    async fn is_routable(&self, current: &AgentSnapshot) -> Result<bool, ProvisionError> {
        let token = self.token().await?;
        match self
            .discovery
            .verify(
                self.client.tenant,
                current.revision.agent_id,
                current,
                &token,
            )
            .await
        {
            Ok(_) => Ok(true),
            Err(DiscoveryError::HttpStatus(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)) => {
                Err(ProvisionError::Refused)
            }
            Err(DiscoveryError::InvalidCardUrl | DiscoveryError::InvalidInterface) => {
                Err(ProvisionError::Invalid)
            }
            Err(_) => Ok(false),
        }
    }

    async fn stop(
        &self,
        owner: &AgentOwner,
        kind: AgentKind,
        account: Option<&AccountId>,
    ) -> Result<(), ProvisionError> {
        if !self.profiles.contains_key(&kind) {
            return Err(ProvisionError::Invalid);
        }
        let name = kind.agent_name(owner);
        loop {
            let Some(record) = self.records(&name).await?.0 else {
                return Ok(());
            };
            let current = self.snapshot(record).await?;
            if current.state == RecordState::Retired {
                return Ok(());
            }
            let token = self.token().await?;
            let session = self.client.session(&token);
            let id = current.revision.agent_id;
            let changed = if let Some(account) = account {
                check_account(&current, account)?;
                if current.state == RecordState::Suspended {
                    return Ok(());
                }
                session
                    .suspend(id, &current.etag, &state_key("suspend", &current)?)
                    .await
            } else {
                session
                    .retire(id, &current.etag, &state_key("retire", &current)?)
                    .await
            };
            match changed {
                Ok(_) => return Ok(()),
                Err(Error::Status(StatusCode::PRECONDITION_FAILED)) => {
                    tokio::time::sleep(POLL_INTERVAL).await;
                }
                Err(error) => return Err(api_error(error)),
            }
        }
    }
}

impl AgentProvisioner for DacPlaneProvisioner {
    async fn ensure_ready(
        &self,
        owner: &AgentOwner,
        kind: AgentKind,
        account: &AccountId,
    ) -> Result<ProvisionedAgent, ProvisionError> {
        let profile = self.profiles.get(&kind).ok_or(ProvisionError::Invalid)?;
        let name = kind.agent_name(owner);
        tokio::time::timeout(self.ready_timeout, self.make_ready(&name, profile, account))
            .await
            .map_err(|_| ProvisionError::NotReady {
                last: AgentState::Saving,
            })??;
        Ok(ProvisionedAgent {
            name,
            state: AgentState::Ready,
        })
    }

    async fn route(
        &self,
        owner: &AgentOwner,
        kind: AgentKind,
        account: &AccountId,
    ) -> Result<ProvisionedRoute, ProvisionError> {
        if !self.profiles.contains_key(&kind) {
            return Err(ProvisionError::Invalid);
        }
        let name = kind.agent_name(owner);
        let Some(record) = self.records(&name).await?.0 else {
            return Ok(ProvisionedRoute::Private(None));
        };
        let current = self.snapshot(record).await?;
        if current.state == RecordState::Retired {
            return Ok(ProvisionedRoute::Private(None));
        }
        check_account(&current, account)?;
        let route = self
            .discovery
            .bound_route(self.client.tenant, current.revision.agent_id, &current)
            .map_err(|_| ProvisionError::Invalid)?;
        let token = self.token().await?;
        Ok(ProvisionedRoute::Private(Some(AgentEndpoint::pinned_a2a(
            AgentId::new(name),
            route.card_url.into(),
            route.rpc_url.into(),
            token.expose_secret().to_owned(),
        ))))
    }

    async fn state(
        &self,
        owner: &AgentOwner,
        kind: AgentKind,
    ) -> Result<Option<AgentState>, ProvisionError> {
        if !self.profiles.contains_key(&kind) {
            return Err(ProvisionError::Invalid);
        }
        let Some(record) = self.records(&kind.agent_name(owner)).await?.0 else {
            return Ok(None);
        };
        let current = self.snapshot(record).await?;
        Ok(match current.state {
            RecordState::Active if self.is_routable(&current).await? => Some(AgentState::Ready),
            RecordState::Active => Some(AgentState::Saving),
            RecordState::Suspended => Some(AgentState::Suspended),
            RecordState::Retired => None,
        })
    }

    async fn suspend(
        &self,
        owner: &AgentOwner,
        kind: AgentKind,
        account: &AccountId,
    ) -> Result<(), ProvisionError> {
        tokio::time::timeout(self.ready_timeout, self.stop(owner, kind, Some(account)))
            .await
            .map_err(ProvisionError::unavailable)?
    }

    async fn delete(&self, owner: &AgentOwner, kind: AgentKind) -> Result<(), ProvisionError> {
        tokio::time::timeout(self.ready_timeout, self.stop(owner, kind, None))
            .await
            .map_err(ProvisionError::unavailable)?
    }
}

fn check_account(current: &AgentSnapshot, account: &AccountId) -> Result<(), ProvisionError> {
    if current
        .billing_account
        .as_ref()
        .is_some_and(|stored| stored.expose_secret() == account.as_str())
    {
        Ok(())
    } else {
        Err(ProvisionError::Refused)
    }
}

fn state_key(action: &str, current: &AgentSnapshot) -> Result<String, ProvisionError> {
    let version = current
        .etag
        .to_str()
        .ok()
        .and_then(|tag| tag.strip_prefix('"')?.strip_suffix('"'))
        .and_then(|version| version.parse::<u64>().ok())
        .ok_or(ProvisionError::Invalid)?;
    Ok(format!(
        "dac-{action}-{}-{version}",
        current.revision.agent_id
    ))
}

fn api_error(error: Error) -> ProvisionError {
    match error {
        Error::Status(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => ProvisionError::Refused,
        Error::Status(StatusCode::CONFLICT) => ProvisionError::Blocked {
            reason: BlockedReason::NameConflict,
        },
        Error::Status(StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY) => {
            ProvisionError::Invalid
        }
        other => ProvisionError::unavailable(other),
    }
}
