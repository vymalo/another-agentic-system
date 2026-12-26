//! [`HttpProjectPayer`]: the [`ProjectPayer`] of shared projects over the model gateway's internal routes
//! (`/internal/projects/...`).
//!
//! | Call | Request | Answer |
//! |---|---|---|
//! | `keep` | `PUT /internal/projects/{project}/pledge` with the statement and the owner | 204, 400 or 422 refused, 409 a newer one is held |
//! | `usage` | `GET /internal/projects/{project}/usage` with the owner, the currency and the month | each person's amount |
//!
//! A 400 of `keep` is a refusal too: the gateway reads a statement more strictly than the orchestrator does (how far ahead a
//! revision may be), and asking again would not help the owner. Any other answer is `Unavailable`. The same statement may be sent again, so both calls are
//! retried once.

use orch_core::{ProjectId, UserId};
use orch_leaf::Signing;
use orch_ports::{PersonSpend, ProjectPayer, ProjectPayerError, SpendQuery};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};

use crate::client::{BuildError, Client, Down, GatewayConfig, cbor, expect, read, refused};

/// The gateway's project routes, as a port.
pub struct HttpProjectPayer {
    client: Client,
}

impl std::fmt::Debug for HttpProjectPayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HttpProjectPayer")
    }
}

impl From<Down> for ProjectPayerError {
    fn from(_: Down) -> Self {
        ProjectPayerError::Unavailable
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeepBody<'a> {
    statement: &'a str,
    owner_subject: &'a str,
}

#[derive(Deserialize)]
struct Usage {
    people: Vec<WireSpend>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireSpend {
    subject: String,
    amount_micros: i64,
}

impl HttpProjectPayer {
    /// An adapter for `cfg`, signing with `signing` (`None`: nothing is sent).
    ///
    /// # Errors
    /// [`BuildError`].
    pub fn new(cfg: &GatewayConfig, signing: Option<Signing>) -> Result<Self, BuildError> {
        Client::new(cfg, signing).map(|client| Self { client })
    }
}

impl ProjectPayer for HttpProjectPayer {
    async fn keep(
        &self,
        project: ProjectId,
        owner: &UserId,
        statement: &str,
    ) -> Result<(), ProjectPayerError> {
        let url = self
            .client
            .url(&["projects", &project.to_string(), "pledge"], None)?;
        let body = cbor(&KeepBody {
            statement,
            owner_subject: owner.as_str(),
        })?;
        let answer = self
            .client
            .send_again(Method::PUT, &url, Some(body))
            .await?;
        match answer.status {
            StatusCode::NO_CONTENT => Ok(()),
            StatusCode::UNPROCESSABLE_ENTITY | StatusCode::BAD_REQUEST => {
                Err(ProjectPayerError::Refused)
            }
            StatusCode::CONFLICT => Err(ProjectPayerError::Stale),
            other => Err(refused(other, "a project's pledge was not answered").into()),
        }
    }

    async fn usage(&self, query: SpendQuery<'_>) -> Result<Vec<PersonSpend>, ProjectPayerError> {
        let mut url = self
            .client
            .url(&["projects", &query.project.to_string(), "usage"], None)?;
        url.query_pairs_mut()
            .append_pair("ownerSubject", query.owner.as_str())
            .append_pair("currency", query.currency)
            .append_pair("month", &query.month.to_string());
        let answer = self.client.send_again(Method::GET, &url, None).await?;
        expect(&answer, StatusCode::OK)?;
        let usage: Usage = read(&answer.body)?;
        Ok(usage
            .people
            .into_iter()
            .map(|spend| PersonSpend {
                person: UserId::new(&spend.subject),
                // a month whose corrections are larger than its use counts as nothing used
                millionths: u64::try_from(spend.amount_micros).unwrap_or(0),
            })
            .collect())
    }
}
