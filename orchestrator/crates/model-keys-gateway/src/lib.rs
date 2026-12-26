//! [`HttpModelKeyGateway`]: the [`ModelKeyGateway`] of a person's own model key over the model gateway's internal
//! routes (`/internal/own-keys/...`).
//!
//! **No key crosses this adapter.** A request holds the person's id, the provider, the vault id and the version of the
//! key in the vault; the gateway reads the key from the vault itself. No type here has a place for a key.
//!
//! Every call is signed with the orchestrator's own leaf ([`orch_leaf::Signing`]): a call with a body on the compact
//! signed wire, a call with none with a `Request-Signature`. A process with no valid leaf sends nothing.
//!
//! **Transport.** The address is `http` or `https`: the same rule as the orchestrator's connection to the model gateway
//! for a model call. The internal API carries no key (a vault id and a version), every call is signed, and the network
//! policy limits the port to the orchestrator, so this connection asks no more than that one does.
//!
//! The body of a request and of an answer is CBOR with text keys. No error holds a URL, a body or the gateway's words:
//! a failure is a class of the check ([`KeyCheckFailure`]) or `Unavailable`. `check` is never retried (the person's next
//! offer repeats it); `forget`, `forget_all` and `set_cap` are retried once, after 200 ms, on a transport error or a 503.

mod client;
mod project_payer;

use std::collections::BTreeMap;
use std::time::Duration;

use orch_core::{ModelKeyState, OwnModel, ProviderId, Timestamp, UsageMonth, UserId};
use orch_leaf::Signing;
use orch_ports::{KeyCheckFailure, KeyStatus, ModelKeyGateway, ModelKeyGatewayError};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};

pub use client::{BuildError, GatewayConfig};
use client::{CALL_TIMEOUT, Client, Down, cbor, expect, read, refused, unavailable};
pub use project_payer::HttpProjectPayer;

/// The time a check may take: the gateway's own budget is 20 s (3 s for the vault, 10 s for the provider, and a
/// margin), so the caller waits longer.
const CHECK_TIMEOUT: Duration = Duration::from_secs(25);

/// The gateway's own-key routes, as a port.
pub struct HttpModelKeyGateway {
    client: Client,
}

impl std::fmt::Debug for HttpModelKeyGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HttpModelKeyGateway")
    }
}

impl From<Down> for ModelKeyGatewayError {
    fn from(_: Down) -> Self {
        ModelKeyGatewayError::Unavailable
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckBody<'a> {
    vault_id: &'a str,
    version: u64,
    /// always present, a number or null: the orchestrator is the source of truth of the cap
    daily_tokens: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CapBody {
    daily_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct Checked {
    models: Vec<OwnModel>,
}

#[derive(Deserialize)]
struct Failure {
    class: String,
}

#[derive(Deserialize)]
struct Statuses {
    providers: Vec<WireStatus>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireStatus {
    provider: String,
    state: String,
    last_used_at: Option<String>,
}

#[derive(Deserialize)]
struct Served {
    models: BTreeMap<String, u64>,
}

impl HttpModelKeyGateway {
    /// An adapter for `cfg`, signing with `signing` (`None`: nothing is sent).
    ///
    /// # Errors
    /// [`BuildError`].
    pub fn new(cfg: &GatewayConfig, signing: Option<Signing>) -> Result<Self, BuildError> {
        Client::new(cfg, signing).map(|client| Self { client })
    }
}

impl ModelKeyGateway for HttpModelKeyGateway {
    async fn check(
        &self,
        owner: &UserId,
        vault_id: &str,
        provider: &ProviderId,
        version: u64,
        daily_cap_tokens: Option<u64>,
    ) -> Result<Vec<OwnModel>, ModelKeyGatewayError> {
        let url = self
            .client
            .url(&["own-keys", owner.as_str(), provider.as_str()], None)?;
        let body = cbor(&CheckBody {
            vault_id,
            version,
            daily_tokens: daily_cap_tokens,
        })?;
        // never retried: a check is the person's offer, and the next one counts toward the hour's ten
        let answer = self
            .client
            .send(Method::PUT, &url, Some(body), CHECK_TIMEOUT)
            .await?;
        match answer.status {
            StatusCode::OK => Ok(read::<Checked>(&answer.body)?.models),
            StatusCode::UNPROCESSABLE_ENTITY => {
                let class = match read::<Failure>(&answer.body)?.class.as_str() {
                    "auth" => KeyCheckFailure::Auth,
                    "quota" => KeyCheckFailure::Quota,
                    "unreachable" => KeyCheckFailure::Unreachable,
                    _ => {
                        return Err(
                            unavailable("the gateway named a class that is not known").into()
                        );
                    }
                };
                Err(ModelKeyGatewayError::Check(class))
            }
            // the gateway holds a newer version than the one asked for: `forget` and the check again puts it back
            StatusCode::CONFLICT => Err(ModelKeyGatewayError::Stale),
            other => Err(refused(other, "the check was not answered").into()),
        }
    }

    async fn forget(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyGatewayError> {
        let url = self
            .client
            .url(&["own-keys", owner.as_str(), provider.as_str()], None)?;
        Ok(expect(
            &self.client.send_again(Method::DELETE, &url, None).await?,
            StatusCode::NO_CONTENT,
        )?)
    }

    async fn forget_all(&self, owner: &UserId) -> Result<(), ModelKeyGatewayError> {
        let url = self.client.url(&["own-keys", owner.as_str()], None)?;
        Ok(expect(
            &self.client.send_again(Method::DELETE, &url, None).await?,
            StatusCode::NO_CONTENT,
        )?)
    }

    async fn status(&self, owner: &UserId) -> Result<Vec<KeyStatus>, ModelKeyGatewayError> {
        let url = self.client.url(&["own-keys", owner.as_str()], None)?;
        let answer = self
            .client
            .send(Method::GET, &url, None, CALL_TIMEOUT)
            .await?;
        expect(&answer, StatusCode::OK)?;
        let wire: Statuses = read(&answer.body)?;
        // a line that is not understood is left out: the list shows the stored row for it
        Ok(wire
            .providers
            .into_iter()
            .filter_map(|p| {
                Some(KeyStatus {
                    provider: ProviderId::parse(&p.provider).ok()?,
                    state: ModelKeyState::parse(&p.state)?,
                    last_used_at: match p.last_used_at {
                        Some(at) => Some(at.parse::<Timestamp>().ok()?),
                        None => None,
                    },
                })
            })
            .collect())
    }

    async fn served(
        &self,
        owner: &UserId,
        month: UsageMonth,
    ) -> Result<BTreeMap<String, u64>, ModelKeyGatewayError> {
        let url = self.client.url(
            &["own-keys", owner.as_str(), "served"],
            Some(&format!("month={month}")),
        )?;
        let answer = self
            .client
            .send(Method::GET, &url, None, CALL_TIMEOUT)
            .await?;
        expect(&answer, StatusCode::OK)?;
        Ok(read::<Served>(&answer.body)?.models)
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<(), ModelKeyGatewayError> {
        let url = self.client.url(
            &["own-keys", owner.as_str(), provider.as_str(), "cap"],
            None,
        )?;
        let body = cbor(&CapBody {
            daily_tokens: daily_cap_tokens,
        })?;
        Ok(expect(
            &self
                .client
                .send_again(Method::PUT, &url, Some(body))
                .await?,
            StatusCode::NO_CONTENT,
        )?)
    }
}
