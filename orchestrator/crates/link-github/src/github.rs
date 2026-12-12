//! The calls to GitHub: the token endpoint, the person's account and the two revocations. Every
//! error is a fixed phrase: none holds a URL, a header, a token or a body.

use std::time::Duration;

use orch_ports::ToolSecret;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde::de::DeserializeOwned;
use url::form_urlencoded;
use zeroize::Zeroizing;

use crate::GithubSettings;
use crate::tokens::{GithubUser, TokenAnswer};

/// The most bytes of an answer that are read.
const MAX_ANSWER_BYTES: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const API_VERSION: &str = "2022-11-28";

/// Why a call to GitHub gave no answer to use. Fixed phrases.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum GithubError {
    /// No connection, no answer in time, or an answer that is not what GitHub sends.
    #[error("GitHub could not be reached")]
    Unreachable,
    /// A `429`, a `5xx`, or a status this code has no meaning for.
    #[error("GitHub answered with an error status")]
    Status(u16),
    /// The token endpoint refused the request with this `error` (`bad_verification_code`, ...).
    #[error("GitHub refused the authorization: {0}")]
    Refused(String),
}

/// The client that speaks to GitHub: no redirect is followed and no proxy of the environment is used.
#[derive(Debug)]
pub(crate) struct Github {
    client: reqwest::Client,
    web: String,
    api: String,
    client_id: String,
    client_secret: ToolSecret,
}

struct Answer {
    status: u16,
    body: Zeroizing<Vec<u8>>,
}

impl Github {
    pub(crate) fn new(settings: &GithubSettings) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .pool_max_idle_per_host(0)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .user_agent(concat!("orch-link-github/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(reqwest::Error::without_url)?;
        Ok(Github {
            client,
            web: settings.web_url.trim_end_matches('/').to_owned(),
            api: settings.api_url.trim_end_matches('/').to_owned(),
            client_id: settings.client_id.clone(),
            client_secret: settings.client_secret.clone(),
        })
    }

    /// Where the person authorizes the App.
    pub(crate) fn authorize_url(&self, redirect_uri: &str, state: &str, challenge: &str) -> String {
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("state", state)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256")
            .finish();
        format!("{}/login/oauth/authorize?{query}", self.web)
    }

    async fn read(response: reqwest::Response) -> Result<Answer, GithubError> {
        let status = response.status().as_u16();
        let mut response = response;
        let mut body = Zeroizing::new(Vec::new());
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if body.len() + chunk.len() > MAX_ANSWER_BYTES {
                        return Err(GithubError::Unreachable);
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(_) => return Err(GithubError::Unreachable),
            }
        }
        Ok(Answer { status, body })
    }

    fn parse<T: DeserializeOwned>(answer: &Answer) -> Result<T, GithubError> {
        serde_json::from_slice(&answer.body).map_err(|_| GithubError::Unreachable)
    }

    /// `POST {webUrl}/login/oauth/access_token`.
    async fn token_request(&self, form: &[(&str, &str)]) -> Result<TokenAnswer, GithubError> {
        let body = {
            let mut serializer = form_urlencoded::Serializer::new(String::new());
            serializer.append_pair("client_id", &self.client_id);
            serializer.append_pair("client_secret", self.client_secret.expose());
            for (name, value) in form {
                serializer.append_pair(name, value);
            }
            Zeroizing::new(serializer.finish())
        };
        let response = self
            .client
            .post(format!("{}/login/oauth/access_token", self.web))
            .header(ACCEPT, "application/json")
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body.as_str().to_owned())
            .send()
            .await
            .map_err(|_| GithubError::Unreachable)?;
        let answer = Self::read(response).await?;
        if answer.status == 429 || answer.status >= 500 {
            return Err(GithubError::Status(answer.status));
        }
        let parsed: TokenAnswer = Self::parse(&answer)?;
        let mut parsed = parsed;
        if let Some(error) = parsed.error.take() {
            return Err(GithubError::Refused(error));
        }
        if !(200..300).contains(&answer.status) {
            return Err(GithubError::Status(answer.status));
        }
        Ok(parsed)
    }

    /// Redeems the `code` of an authorization.
    pub(crate) async fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<TokenAnswer, GithubError> {
        self.token_request(&[
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
        ])
        .await
    }

    /// Redeems a refresh token. The old access and refresh tokens end when it succeeds.
    pub(crate) async fn refresh(&self, refresh_token: &str) -> Result<TokenAnswer, GithubError> {
        self.token_request(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ])
        .await
    }

    /// `GET {apiUrl}/user` with the new token: the id and the login of the account.
    pub(crate) async fn user(&self, access_token: &str) -> Result<GithubUser, GithubError> {
        let response = self
            .client
            .get(format!("{}/user", self.api))
            .bearer_auth(access_token)
            .header(ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", API_VERSION)
            .send()
            .await
            .map_err(|_| GithubError::Unreachable)?;
        let answer = Self::read(response).await?;
        if answer.status != 200 {
            return Err(GithubError::Status(answer.status));
        }
        Self::parse(&answer)
    }

    /// `DELETE {apiUrl}/applications/{client_id}/{what}` with the token in the body: `token` ends this
    /// one token, `grant` the authorization and every token of the person for this App. `204` is done
    /// and `404` is "already gone"; both are `true`. Any other answer is an error.
    async fn revoke(&self, what: &str, access_token: &str) -> Result<(), GithubError> {
        let body = Zeroizing::new(
            serde_json::to_vec(&serde_json::json!({ "access_token": access_token }))
                .map_err(|_| GithubError::Unreachable)?,
        );
        let response = self
            .client
            .delete(format!(
                "{}/applications/{}/{what}",
                self.api,
                form_urlencoded::byte_serialize(self.client_id.as_bytes()).collect::<String>()
            ))
            .basic_auth(&self.client_id, Some(self.client_secret.expose()))
            .header(ACCEPT, "application/vnd.github+json")
            .header(CONTENT_TYPE, "application/json")
            .header("X-GitHub-Api-Version", API_VERSION)
            .body(body.to_vec())
            .send()
            .await
            .map_err(|_| GithubError::Unreachable)?;
        let status = response.status().as_u16();
        match status {
            204 | 404 => Ok(()),
            other => Err(GithubError::Status(other)),
        }
    }

    /// Ends one token.
    pub(crate) async fn revoke_token(&self, access_token: &str) -> Result<(), GithubError> {
        self.revoke("token", access_token).await
    }

    /// Ends the authorization: the grant and every token of the person for this App.
    pub(crate) async fn revoke_grant(&self, access_token: &str) -> Result<(), GithubError> {
        self.revoke("grant", access_token).await
    }
}
