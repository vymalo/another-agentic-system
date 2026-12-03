//! The dac-plane provisioner composition for the normal configuration-file entry point.

use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use orch_app::{PrivateProvisioning, Provisioning};
use orch_config::Validated;
use orch_ports::{
    AgentKind, AgentOwner, PlatformCredentials, PlatformCredentialsError, PlatformToken,
    PlatformTokenFuture,
};
use orch_provisioner_dac_plane::{A2aDiscovery, AgentClient, DacPlaneProvisioner, Profile};
use reqwest::{Certificate, Url};
use uuid::Uuid;

use crate::config::ConfigError;

const MAX_BEARER_BYTES: u64 = 64 * 1024;

#[derive(Clone)]
pub struct Settings {
    surface: Url,
    gateway: Url,
    tenant: Uuid,
    profile: Profile,
    owners: Vec<AgentOwner>,
    bearer_file: PathBuf,
    pub ca: Option<Certificate>,
    request_timeout: Duration,
    ready_timeout: Duration,
}

impl Settings {
    pub fn from_file(valid: &Validated) -> Result<Option<Self>, ConfigError> {
        let Some(cfg) = &valid.config.dac_plane_provisioner else {
            return Ok(None);
        };
        let owners = cfg
            .owners
            .iter()
            .map(|owner| {
                if owner.len() != 24
                    || !owner
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                {
                    return Err(invalid(
                        "dacPlaneProvisioner.owners",
                        "expected a 24-digit lower-case hex owner key",
                    ));
                }
                AgentOwner::new(owner)
                    .map_err(|_| invalid("dacPlaneProvisioner.owners", "invalid owner key"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let ca = cfg
            .ca_file
            .as_ref()
            .map(|path| {
                let bytes = std::fs::read(valid.base_dir.join(path)).map_err(|_| {
                    invalid("dacPlaneProvisioner.caFile", "cannot read the CA file")
                })?;
                Certificate::from_pem(&bytes).map_err(|_| {
                    invalid("dacPlaneProvisioner.caFile", "expected a PEM certificate")
                })
            })
            .transpose()?;
        Ok(Some(Self {
            surface: origin(&cfg.surface_url, "dacPlaneProvisioner.surfaceUrl")?,
            gateway: origin(&cfg.a2a_url, "dacPlaneProvisioner.a2aUrl")?,
            tenant: uuid(&cfg.tenant_id, "dacPlaneProvisioner.tenantId")?,
            profile: Profile {
                name: String::new(),
                role: cfg.role.clone(),
                instructions: cfg.instructions.clone(),
                provider_id: uuid(
                    &cfg.runtime_provider_id,
                    "dacPlaneProvisioner.runtimeProviderId",
                )?,
                environment_provider_id: uuid(
                    &cfg.environment_provider_id,
                    "dacPlaneProvisioner.environmentProviderId",
                )?,
            },
            owners,
            bearer_file: valid.base_dir.join(&cfg.bearer_token_file),
            ca,
            request_timeout: Duration::from_secs(cfg.request_timeout_secs),
            ready_timeout: Duration::from_secs(cfg.ready_timeout_secs),
        }))
    }

    pub fn build(&self) -> Result<PrivateProvisioning, ConfigError> {
        let client = AgentClient::new(
            self.surface.clone(),
            self.tenant,
            self.request_timeout,
            self.ca.clone(),
        )
        .map_err(|_| {
            invalid(
                "dacPlaneProvisioner.surfaceUrl",
                "cannot build the Surface API client",
            )
        })?;
        let discovery =
            A2aDiscovery::new(self.gateway.clone(), self.request_timeout, self.ca.clone())
                .map_err(|_| {
                    invalid(
                        "dacPlaneProvisioner.a2aUrl",
                        "cannot build the A2A discovery client",
                    )
                })?;
        let provisioner = DacPlaneProvisioner::new(
            client,
            discovery,
            Arc::new(BearerFile(self.bearer_file.clone())),
            [(AgentKind::Coder, self.profile.clone())]
                .into_iter()
                .collect(),
            self.ready_timeout,
        );
        Ok(PrivateProvisioning::new(
            Provisioning::new(provisioner, [AgentKind::Coder], self.ready_timeout),
            self.tenant,
            self.owners.clone(),
        ))
    }
}

fn invalid(var: &'static str, reason: &str) -> ConfigError {
    ConfigError::Invalid {
        var,
        reason: reason.to_owned(),
    }
}

fn origin(value: &str, var: &'static str) -> Result<Url, ConfigError> {
    let invalid_origin = || invalid(var, "expected an HTTPS origin");
    let url = Url::parse(value).map_err(|_| invalid_origin())?;
    if url.scheme() != "https"
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid_origin());
    }
    Ok(url)
}

fn uuid(value: &str, var: &'static str) -> Result<Uuid, ConfigError> {
    Uuid::parse_str(value)
        .ok()
        .filter(|id| !id.is_nil())
        .ok_or_else(|| invalid(var, "expected a non-nil UUID"))
}

struct BearerFile(PathBuf);

fn read_bearer(path: &Path) -> Result<PlatformToken, PlatformCredentialsError> {
    if !std::fs::metadata(path)
        .map_err(|_| PlatformCredentialsError::Unavailable)?
        .is_file()
    {
        return Err(PlatformCredentialsError::Refused);
    }
    let file = File::open(path).map_err(|_| PlatformCredentialsError::Unavailable)?;
    let mut bytes = String::new();
    file.take(MAX_BEARER_BYTES + 1)
        .read_to_string(&mut bytes)
        .map_err(|_| PlatformCredentialsError::Unavailable)?;
    if bytes.len() as u64 > MAX_BEARER_BYTES {
        return Err(PlatformCredentialsError::Refused);
    }
    bytes.truncate(bytes.trim_end().len());
    if bytes.is_empty()
        || bytes.bytes().any(|b| {
            !b.is_ascii_alphanumeric()
                && !matches!(b, b'-' | b'.' | b'_' | b'~' | b'+' | b'/' | b'=')
        })
    {
        return Err(PlatformCredentialsError::Refused);
    }
    Ok(PlatformToken::new(bytes))
}

impl PlatformCredentials for BearerFile {
    fn token(&self) -> PlatformTokenFuture<'_> {
        let path = self.0.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || read_bearer(&path))
                .await
                .map_err(|_| PlatformCredentialsError::Unavailable)?
        })
    }
}
