//! [`OpenBaoWebhookSecrets`]: a read of the App's `webhook_secret` in OpenBao KV v2.
//!
//! The pod logs in with its projected service-account token (`auth/<mount>/login`, a role that may **read**
//! `<kv>/data/github-apps/*`; see `docs/openbao-policy.md`), and reads `GET /v1/<kv>/data/<path>`. The answer has
//! the field `webhook_secret` the platform wrote. While a rotation lasts the version before the current one is
//! read too, so both secrets verify.
//!
//! No write, no listing, no metadata call: the policy the owner adds grants `read` on the data path only. No
//! error holds a URL, a path, a token or a secret.

use std::path::PathBuf;
use std::time::Duration;

use futures::future::BoxFuture;
use orch_ports::GithubAppsError;
use reqwest::StatusCode;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use url::Url;

use crate::registry::WebhookSecretSource;

/// The most an answer of OpenBao may weigh.
const MAX_BODY: usize = 256 * 1024;
/// The field the platform writes the App's webhook secret in.
const FIELD: &str = "webhook_secret";

/// How the reader gets a token.
#[derive(Clone)]
pub enum OpenBaoAuth {
    /// The Kubernetes auth method: the pod's service-account token, read at each login, logs in to `role`.
    Kubernetes {
        /// The role of the method this pod logs in as.
        role: String,
        /// The method's mount (`kubernetes`).
        mount: String,
        /// The file the service-account token is read from.
        token_file: PathBuf,
    },
    /// A token the caller holds (a development OpenBao).
    Token(SecretString),
}

impl std::fmt::Debug for OpenBaoAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenBaoAuth(<redacted>)")
    }
}

/// How to reach the KV v2 mount.
#[derive(Debug, Clone)]
pub struct OpenBaoWebhookConfig {
    /// OpenBao's address (`https://bao.internal:8200`).
    pub address: String,
    /// The KV v2 mount (`secret`).
    pub mount: String,
    /// The login.
    pub auth: OpenBaoAuth,
    /// PEM certificates OpenBao's certificate is also checked against (a private authority).
    pub ca_pem: Option<String>,
    /// The per-request timeout.
    pub timeout: Duration,
}

/// Why the reader could not be built.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The address is not an `http` or `https` URL with a host.
    #[error("the OpenBao address is not usable")]
    BadAddress,
    /// The mount, or the role, is not a name.
    #[error("the OpenBao mount or role is not a name")]
    BadName,
    /// The CA bundle is not PEM.
    #[error("the OpenBao CA is not PEM")]
    BadCa,
    /// The HTTP client could not be made.
    #[error("cannot build the OpenBao HTTP client")]
    Http,
}

/// The reader.
pub struct OpenBaoWebhookSecrets {
    http: reqwest::Client,
    base: Url,
    mount: String,
    auth: OpenBaoAuth,
    token: Mutex<Option<SecretString>>,
}

impl std::fmt::Debug for OpenBaoWebhookSecrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenBaoWebhookSecrets")
    }
}

fn is_name(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 128
        && raw.split('/').all(|s| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
}

#[derive(Deserialize)]
struct Login {
    auth: LoginAuth,
}
#[derive(Deserialize)]
struct LoginAuth {
    client_token: String,
}

#[derive(Deserialize)]
struct Read {
    data: ReadData,
}
#[derive(Deserialize)]
struct ReadData {
    data: Option<Value>,
    metadata: Option<Meta>,
}
#[derive(Deserialize)]
struct Meta {
    version: u64,
}

fn failed(what: &str) -> GithubAppsError {
    GithubAppsError(format!("OpenBao: {what}"))
}

/// The body of `response`, at most [`MAX_BODY`]: read chunk by chunk, so a longer one is refused as
/// soon as it passes the cap and the rest is never read.
async fn capped(
    mut response: reqwest::Response,
    unreadable: &str,
    too_large: &str,
) -> Result<Vec<u8>, GithubAppsError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| failed(unreadable))? {
        if chunk.len() > MAX_BODY - body.len() {
            return Err(failed(too_large));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

impl OpenBaoWebhookSecrets {
    /// A reader for `cfg`.
    ///
    /// # Errors
    /// [`BuildError`].
    pub fn new(cfg: OpenBaoWebhookConfig) -> Result<Self, BuildError> {
        let base = Url::parse(cfg.address.trim()).map_err(|_| BuildError::BadAddress)?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
        {
            return Err(BuildError::BadAddress);
        }
        if !is_name(&cfg.mount) {
            return Err(BuildError::BadName);
        }
        if let OpenBaoAuth::Kubernetes { role, mount, .. } = &cfg.auth
            && (!is_name(role) || !is_name(mount))
        {
            return Err(BuildError::BadName);
        }
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let mut builder = reqwest::Client::builder()
            .timeout(cfg.timeout)
            .connect_timeout(cfg.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy();
        if let Some(pem) = &cfg.ca_pem {
            let roots = reqwest::Certificate::from_pem_bundle(pem.as_bytes())
                .map_err(|_| BuildError::BadCa)?;
            if roots.is_empty() {
                return Err(BuildError::BadCa);
            }
            for root in roots {
                builder = builder.add_root_certificate(root);
            }
        }
        let http = builder.build().map_err(|_| BuildError::Http)?;
        Ok(Self {
            http,
            base,
            mount: cfg.mount,
            auth: cfg.auth,
            token: Mutex::new(None),
        })
    }

    fn url(&self, path: &str) -> Url {
        let mut url = self.base.clone();
        url.set_path(&format!(
            "{}/{}",
            self.base.path().trim_end_matches('/'),
            path
        ));
        url
    }

    async fn login(&self) -> Result<SecretString, GithubAppsError> {
        match &self.auth {
            OpenBaoAuth::Token(token) => Ok(token.clone()),
            OpenBaoAuth::Kubernetes {
                role,
                mount,
                token_file,
            } => {
                let jwt = tokio::fs::read_to_string(token_file)
                    .await
                    .map_err(|_| failed("the service-account token cannot be read"))?;
                let response = self
                    .http
                    .post(self.url(&format!("v1/auth/{mount}/login")))
                    .json(&json!({"role": role, "jwt": jwt.trim()}))
                    .send()
                    .await
                    .map_err(|_| failed("the login did not reach it"))?;
                match response.status() {
                    StatusCode::OK => {}
                    StatusCode::FORBIDDEN | StatusCode::BAD_REQUEST => {
                        return Err(failed("the login was refused"));
                    }
                    _ => return Err(failed("the login failed")),
                }
                let body = capped(
                    response,
                    "the login answer is unreadable",
                    "the login answer is too large",
                )
                .await?;
                let login: Login = serde_json::from_slice(&body)
                    .map_err(|_| failed("the login answer is not what was expected"))?;
                Ok(SecretString::from(login.auth.client_token))
            }
        }
    }

    async fn token(&self, fresh: bool) -> Result<SecretString, GithubAppsError> {
        let mut held = self.token.lock().await;
        if !fresh && let Some(token) = held.as_ref() {
            return Ok(token.clone());
        }
        let token = self.login().await?;
        *held = Some(token.clone());
        Ok(token)
    }

    /// One read of `path`, at `version` when one is asked; the secret, and the version it is.
    async fn read(
        &self,
        path: &str,
        version: Option<u64>,
    ) -> Result<Option<(SecretString, u64)>, GithubAppsError> {
        let mut url = self.url(&format!("v1/{}/data/{path}", self.mount));
        if let Some(v) = version {
            url.query_pairs_mut().append_pair("version", &v.to_string());
        }
        for fresh in [false, true] {
            let token = self.token(fresh).await?;
            let response = self
                .http
                .get(url.clone())
                .header("X-Vault-Token", token.expose_secret())
                .send()
                .await
                .map_err(|_| failed("the read did not reach it"))?;
            match response.status() {
                StatusCode::OK => {
                    let body = capped(
                        response,
                        "the read answer is unreadable",
                        "the read answer is too large",
                    )
                    .await?;
                    let read: Read = serde_json::from_slice(&body)
                        .map_err(|_| failed("the read answer is not what was expected"))?;
                    let secret = read
                        .data
                        .data
                        .as_ref()
                        .and_then(|d| d.get(FIELD))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(|s| SecretString::from(s.to_owned()));
                    let version = read.data.metadata.map_or(0, |m| m.version);
                    return Ok(secret.map(|s| (s, version)));
                }
                // The token OpenBao no longer accepts: one fresh login, then the verdict.
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED if !fresh => {}
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => {
                    return Err(failed("the read was refused"));
                }
                StatusCode::NOT_FOUND => return Ok(None),
                _ => return Err(failed("the read failed")),
            }
        }
        Err(failed("the read was refused"))
    }
}

impl WebhookSecretSource for OpenBaoWebhookSecrets {
    fn webhook_secrets<'a>(
        &'a self,
        path: &'a str,
    ) -> BoxFuture<'a, Result<Vec<SecretString>, GithubAppsError>> {
        Box::pin(async move {
            if !is_name(path) {
                return Err(failed("the secret path is not a path"));
            }
            let Some((current, version)) = self.read(path, None).await? else {
                return Err(failed("the App has no webhook secret"));
            };
            let mut all = vec![current];
            // During a rotation the version before is still good: both verify. An older version that is gone,
            // or has no secret, is no error.
            if version > 1
                && let Ok(Some((previous, _))) = self.read(path, Some(version - 1)).await
                && previous.expose_secret() != all[0].expose_secret()
            {
                all.push(previous);
            }
            Ok(all)
        })
    }
}
