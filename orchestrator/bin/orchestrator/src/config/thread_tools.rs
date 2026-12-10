//! The thread-tools endpoint (`thread-tools/v1`, ADR 0023): its variables and parse.

#[cfg(feature = "surface-thread-tools")]
use std::sync::Arc;
#[cfg(feature = "surface-thread-tools")]
use std::time::Duration;

#[cfg(feature = "surface-thread-tools")]
use orch_thread_token::{
    DEFAULT_TTL_SECS, MAX_TTL_SECS, MIN_TTL_SECS, ThreadToolsIssuer, ThreadToolsKeys,
};
#[cfg(feature = "surface-thread-tools")]
use secrecy::SecretString;

#[cfg(feature = "surface-thread-tools")]
use super::error::ConfigError;
#[cfg(feature = "surface-thread-tools")]
use super::hosts::parse_host_list;
#[cfg(feature = "surface-thread-tools")]
use super::settings::ThreadToolsSettings;
#[cfg(feature = "surface-thread-tools")]
use super::surface::Surface;
#[cfg(feature = "surface-thread-tools")]
use super::values::number;

/// The raw values of the thread-tools variables (blank already counted as unset).
#[cfg(feature = "surface-thread-tools")]
pub(super) struct ThreadToolsVars {
    pub(super) secret: Option<String>,
    pub(super) previous: Option<String>,
    pub(super) url: Option<String>,
    pub(super) ttl_secs: Option<String>,
    pub(super) allowed_hosts: Option<String>,
}

/// The thread-tools settings (`THREAD_TOOLS_*`): none when neither the secret nor the URL is set
/// and the surface is not named; both or neither otherwise. `mounted` is whether `ORCH_SURFACES`
/// names `thread-tools`, in which case they are required, in every role.
#[cfg(feature = "surface-thread-tools")]
pub(super) fn thread_tools(
    vars: ThreadToolsVars,
    mounted: bool,
) -> Result<Option<ThreadToolsSettings>, ConfigError> {
    const SECRET: &str = "THREAD_TOOLS_SECRET";
    const PREVIOUS: &str = "THREAD_TOOLS_SECRET_PREVIOUS";
    const URL: &str = "THREAD_TOOLS_URL";
    let ttl = number(
        vars.ttl_secs,
        "THREAD_TOOLS_TOKEN_TTL_SECS",
        DEFAULT_TTL_SECS,
        MIN_TTL_SECS,
    )?;
    if ttl > MAX_TTL_SECS {
        return Err(ConfigError::Invalid {
            var: "THREAD_TOOLS_TOKEN_TTL_SECS",
            reason: format!("must be at most {MAX_TTL_SECS}"),
        });
    }
    // Read whatever else is set, so that a typo is refused here and not quietly ignored.
    let explicit_hosts = vars
        .allowed_hosts
        .map(|raw| parse_host_list("THREAD_TOOLS_ALLOWED_HOSTS", &raw))
        .transpose()?;
    let (secret, url) = match (vars.secret, vars.url) {
        (Some(secret), Some(url)) => (secret, url),
        (None, None) if mounted => {
            return Err(ConfigError::MissingForSurface {
                var: SECRET,
                surface: Surface::ThreadTools.name(),
            });
        }
        (None, None) => {
            // A previous key with no current one is a mistake to say, not to ignore.
            if vars.previous.is_some() {
                return Err(ConfigError::Invalid {
                    var: PREVIOUS,
                    reason: format!("{SECRET} is not set; the previous key only verifies"),
                });
            }
            return Ok(None);
        }
        (Some(_), None) => {
            return Err(ConfigError::Invalid {
                var: SECRET,
                reason: format!("{URL} is not set; set both or neither"),
            });
        }
        (None, Some(_)) => {
            return Err(ConfigError::Invalid {
                var: URL,
                reason: format!("{SECRET} is not set; set both or neither"),
            });
        }
    };
    let keys = ThreadToolsKeys::new(
        SecretString::from(secret),
        vars.previous.map(SecretString::from),
    )
    .map_err(|e| ConfigError::Invalid {
        var: match e {
            orch_thread_token::KeyError::TooShort { which: "previous" }
            | orch_thread_token::KeyError::Same => PREVIOUS,
            _ => SECRET,
        },
        reason: e.to_string(),
    })?;
    let issuer = ThreadToolsIssuer::new(keys, &url, Duration::from_secs(ttl)).map_err(|e| {
        ConfigError::Invalid {
            var: URL,
            reason: e.to_string(),
        }
    })?;
    let allowed_hosts = explicit_hosts.unwrap_or_else(|| vec![issuer.host().to_owned()]);
    Ok(Some(ThreadToolsSettings {
        issuer: Arc::new(issuer),
        allowed_hosts,
    }))
}
