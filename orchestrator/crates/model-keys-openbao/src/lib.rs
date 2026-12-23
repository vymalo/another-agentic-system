//! [`OpenBaoModelKeys`]: the [`ModelKeyVault`] of a person's own model key, a **write-only** adapter over OpenBao
//! KV v2.
//!
//! The key of a person's provider is kept at `<mount>/data/<prefix>/<person>/model-keys/<provider>`. The
//! orchestrator's role (`docs/openbao-policy.md`) may create and update that data path, destroy versions of it
//! and delete its metadata. It may not read it and may not list: this adapter has no method that asks to, and a
//! test of the adapter fails on any `GET` or `LIST` it sends. The model gateway is the one reader, with a role
//! of its own that may read and may not write.
//!
//! | Call | Request |
//! |---|---|
//! | [`write`](ModelKeyVault::write) | `POST /v1/<mount>/data/<path>` with `{"data": {"key": ...}}`; the answer's `data.version` |
//! | [`destroy`](ModelKeyVault::destroy) | `PUT /v1/<mount>/destroy/<path>` with `{"versions": [n]}` |
//! | [`delete`](ModelKeyVault::delete) | `DELETE /v1/<mount>/metadata/<path>`: every version and the metadata |
//!
//! The login is the pod's Kubernetes login (the service-account token, read at each login) or, for a
//! development OpenBao, a token the caller holds. A token OpenBao no longer accepts is replaced once, then the
//! verdict stands.
//!
//! No error holds a URL, a path, a token or a key: every failure is reduced to [`ModelKeyVaultError`]. A person
//! id that is not a safe path segment is refused before any request.

use std::path::PathBuf;
use std::time::Duration;

use orch_core::ProviderId;
use orch_ports::{ModelKeyVault, ModelKeyVaultError, SecretMaterial};
use reqwest::StatusCode;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;
use url::Url;
use zeroize::Zeroizing;

/// The most an answer of OpenBao may weigh.
const MAX_BODY: usize = 256 * 1024;

/// How the vault gets a token.
#[derive(Clone)]
pub enum BaoAuth {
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

impl std::fmt::Debug for BaoAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BaoAuth(<redacted>)")
    }
}

/// How to reach the KV v2 mount.
#[derive(Debug, Clone)]
pub struct OpenBaoModelKeysConfig {
    /// OpenBao's address (`https://bao.internal:8200`).
    pub address: String,
    /// The KV v2 mount (`secret`).
    pub mount: String,
    /// The path under the mount the people's keys are under (`people`).
    pub path_prefix: String,
    /// The login.
    pub auth: BaoAuth,
    /// PEM certificates OpenBao's certificate is also checked against (a private authority).
    pub ca_pem: Option<String>,
    /// The per-request timeout.
    pub timeout: Duration,
    /// Allows an `http://` address. **False in a deployment**: a key travels in the body of the write, and only a
    /// development OpenBao on a loopback address is spoken to without TLS.
    pub allow_insecure: bool,
}

/// Why the vault could not be built.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The address is not an `http` or `https` URL with a host.
    #[error("the OpenBao address is not usable")]
    BadAddress,
    /// The address is `http://` and the configuration did not allow it.
    #[error("the OpenBao address is not https")]
    Insecure,
    /// The mount, the prefix or the role is not a name.
    #[error("the OpenBao mount, prefix or role is not a name")]
    BadName,
    /// The CA bundle is not PEM.
    #[error("the OpenBao CA is not PEM")]
    BadCa,
    /// The HTTP client could not be made.
    #[error("cannot build the OpenBao HTTP client")]
    Http,
}

/// The write-only vault.
pub struct OpenBaoModelKeys {
    http: reqwest::Client,
    base: Url,
    mount: String,
    prefix: String,
    auth: BaoAuth,
    token: Mutex<Option<SecretString>>,
}

impl std::fmt::Debug for OpenBaoModelKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenBaoModelKeys")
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

/// The id the vault knows a person by: 32 lower-case hex digits, made at random and kept with the person. It is
/// never the person's own id, so no e-mail address, no `sub` and nothing a person chose is in a path.
fn is_vault_id(raw: &str) -> bool {
    raw.len() == 32 && raw.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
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
struct Written {
    data: WrittenData,
}
#[derive(Deserialize)]
struct WrittenData {
    version: u64,
}

fn unavailable(what: &'static str) -> ModelKeyVaultError {
    tracing::debug!(what, "the model key vault is unavailable");
    ModelKeyVaultError::Unavailable
}

fn refused(what: &'static str) -> ModelKeyVaultError {
    tracing::debug!(what, "the model key vault refused");
    ModelKeyVaultError::Refused
}

impl OpenBaoModelKeys {
    /// A vault for `cfg`.
    ///
    /// # Errors
    /// [`BuildError`].
    pub fn new(cfg: OpenBaoModelKeysConfig) -> Result<Self, BuildError> {
        let base = Url::parse(cfg.address.trim()).map_err(|_| BuildError::BadAddress)?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
        {
            return Err(BuildError::BadAddress);
        }
        if base.scheme() == "http" && !cfg.allow_insecure {
            return Err(BuildError::Insecure);
        }
        if !is_name(&cfg.mount) || !is_name(&cfg.path_prefix) {
            return Err(BuildError::BadName);
        }
        if let BaoAuth::Kubernetes { role, mount, .. } = &cfg.auth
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
            prefix: cfg.path_prefix,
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

    /// `<prefix>/<vault id>/model-keys/<provider>`, or `None` for an id that is not a vault id.
    fn key_path(&self, vault_id: &str, provider: &ProviderId) -> Option<String> {
        is_vault_id(vault_id).then(|| {
            format!(
                "{}/{vault_id}/model-keys/{}",
                self.prefix,
                provider.as_str()
            )
        })
    }

    async fn login(&self) -> Result<SecretString, ModelKeyVaultError> {
        match &self.auth {
            BaoAuth::Token(token) => Ok(token.clone()),
            BaoAuth::Kubernetes {
                role,
                mount,
                token_file,
            } => {
                let jwt = tokio::fs::read_to_string(token_file)
                    .await
                    .map_err(|_| refused("the service-account token cannot be read"))?;
                let response = self
                    .http
                    .post(self.url(&format!("v1/auth/{mount}/login")))
                    .json(&json!({"role": role, "jwt": jwt.trim()}))
                    .send()
                    .await
                    .map_err(|_| unavailable("the login did not reach it"))?;
                match response.status() {
                    StatusCode::OK => {}
                    StatusCode::FORBIDDEN | StatusCode::BAD_REQUEST => {
                        return Err(refused("the login was refused"));
                    }
                    _ => return Err(unavailable("the login failed")),
                }
                let body = response
                    .bytes()
                    .await
                    .map_err(|_| unavailable("the login answer is unreadable"))?;
                if body.len() > MAX_BODY {
                    return Err(refused("the login answer is too large"));
                }
                let login: Login = serde_json::from_slice(&body)
                    .map_err(|_| refused("the login answer is not what was expected"))?;
                Ok(SecretString::from(login.auth.client_token))
            }
        }
    }

    async fn token(&self, fresh: bool) -> Result<SecretString, ModelKeyVaultError> {
        let mut held = self.token.lock().await;
        if !fresh && let Some(token) = held.as_ref() {
            return Ok(token.clone());
        }
        let token = self.login().await?;
        *held = Some(token.clone());
        Ok(token)
    }

    /// One request that changes something: with the token, and once more with a fresh one when OpenBao no
    /// longer accepts the first. Answers the body of a success.
    async fn send(
        &self,
        method: reqwest::Method,
        path: String,
        body: Option<Zeroizing<Vec<u8>>>,
    ) -> Result<Vec<u8>, ModelKeyVaultError> {
        let url = self.url(&path);
        for fresh in [false, true] {
            let token = self.token(fresh).await?;
            let mut request = self
                .http
                .request(method.clone(), url.clone())
                .header("X-Vault-Token", token.expose_secret());
            if let Some(body) = &body {
                // a copy the client consumes and that wipes itself when the last reference to it is dropped
                let copy = bytes::Bytes::from_owner(Zeroizing::new(body.to_vec()));
                request = request
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(copy);
            }
            let response = request
                .send()
                .await
                .map_err(|_| unavailable("the request did not reach it"))?;
            match response.status() {
                s if s.is_success() => {
                    let bytes = response
                        .bytes()
                        .await
                        .map_err(|_| unavailable("the answer is unreadable"))?;
                    if bytes.len() > MAX_BODY {
                        return Err(refused("the answer is too large"));
                    }
                    return Ok(bytes.to_vec());
                }
                // A token OpenBao no longer accepts: one fresh login, then the verdict.
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED if !fresh => {}
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => {
                    return Err(refused("the request was refused"));
                }
                s if s.is_server_error() || s == StatusCode::TOO_MANY_REQUESTS => {
                    return Err(unavailable("the vault failed"));
                }
                _ => return Err(refused("the request was not accepted")),
            }
        }
        Err(refused("the request was refused"))
    }
}

/// A JSON body in a buffer that is wiped when it is dropped.
fn body_of(value: &impl serde::Serialize) -> Result<Zeroizing<Vec<u8>>, ModelKeyVaultError> {
    serde_json::to_vec(value)
        .map(Zeroizing::new)
        .map_err(|_| refused("a body does not encode"))
}

#[derive(serde::Serialize)]
struct WriteBody<'a> {
    data: WriteData<'a>,
}
#[derive(serde::Serialize)]
struct WriteData<'a> {
    key: &'a str,
}

impl ModelKeyVault for OpenBaoModelKeys {
    async fn write(
        &self,
        vault_id: &str,
        provider: &ProviderId,
        key: &SecretMaterial,
    ) -> Result<u64, ModelKeyVaultError> {
        let path = self
            .key_path(vault_id, provider)
            .ok_or_else(|| refused("the person is not a vault id"))?;
        let text = std::str::from_utf8(key.expose()).map_err(|_| refused("the key is not text"))?;
        let body = body_of(&WriteBody {
            data: WriteData { key: text },
        })?;
        let answer = self
            .send(
                reqwest::Method::POST,
                format!("v1/{}/data/{path}", self.mount),
                Some(body),
            )
            .await?;
        let written: Written = serde_json::from_slice(&answer)
            .map_err(|_| refused("the write answer is not what was expected"))?;
        Ok(written.data.version)
    }

    async fn destroy(
        &self,
        vault_id: &str,
        provider: &ProviderId,
        versions: &[u64],
    ) -> Result<(), ModelKeyVaultError> {
        // KV v2 answers 400 to a destroy that names no version: nothing is sent
        if versions.is_empty() {
            return Err(ModelKeyVaultError::Refused);
        }
        let path = self
            .key_path(vault_id, provider)
            .ok_or_else(|| refused("the person is not a vault id"))?;
        self.send(
            reqwest::Method::PUT,
            format!("v1/{}/destroy/{path}", self.mount),
            Some(body_of(&json!({"versions": versions}))?),
        )
        .await
        .map(|_| ())
    }

    async fn delete(
        &self,
        vault_id: &str,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyVaultError> {
        let path = self
            .key_path(vault_id, provider)
            .ok_or_else(|| refused("the person is not a vault id"))?;
        self.send(
            reqwest::Method::DELETE,
            format!("v1/{}/metadata/{path}", self.mount),
            None,
        )
        .await
        .map(|_| ())
    }

    /// KV v2 deletes a path by its name and cannot list under the orchestrator's policy, so the caller names the
    /// providers: every one the person ever had a key of, not only today's list. A key that is not there is a
    /// success.
    async fn erase_person(
        &self,
        vault_id: &str,
        providers: &[ProviderId],
    ) -> Result<(), ModelKeyVaultError> {
        for provider in providers {
            self.delete(vault_id, provider).await?;
        }
        Ok(())
    }
}
