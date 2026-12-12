//! What is sealed under a link's key and under its pending flow's key, and the answers of GitHub's
//! token endpoint. Every type that holds a token prints `[redacted]` and wipes its text on drop.

use std::fmt;

use jiff::Timestamp;
use orch_ports::{SecretMaterial, StateDigest};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

/// The tokens of a link, as they are sealed (`SecretServer::link(github)`). The version lets a later
/// build read what this one wrote.
#[derive(Serialize, Deserialize)]
pub(crate) struct Tokens {
    v: u8,
    access: String,
    refresh: String,
    access_expires_at: Timestamp,
}

impl Drop for Tokens {
    fn drop(&mut self) {
        self.access.zeroize();
        self.refresh.zeroize();
    }
}

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tokens([redacted])")
    }
}

impl Tokens {
    pub(crate) fn new(access: String, refresh: String, access_expires_at: Timestamp) -> Self {
        Tokens {
            v: 1,
            access,
            refresh,
            access_expires_at,
        }
    }

    pub(crate) fn access(&self) -> &str {
        &self.access
    }

    pub(crate) fn refresh(&self) -> &str {
        &self.refresh
    }

    pub(crate) fn access_expires_at(&self) -> Timestamp {
        self.access_expires_at
    }

    /// The bytes to seal. `None` only when the document cannot be written, which a struct of text
    /// and a timestamp cannot be.
    pub(crate) fn seal(&self) -> Option<SecretMaterial> {
        let bytes = Zeroizing::new(serde_json::to_vec(self).ok()?);
        SecretMaterial::new(bytes.to_vec()).ok()
    }

    /// Reads what [`seal`](Self::seal) wrote. `None` for anything else, a document of another
    /// version included.
    pub(crate) fn open(material: &SecretMaterial) -> Option<Self> {
        let tokens: Tokens = serde_json::from_slice(material.expose()).ok()?;
        (tokens.v == 1).then_some(tokens)
    }
}

/// What a flow that has begun keeps sealed (`SecretServer::link_pending_flow(github)`): the PKCE
/// verifier, the redirect address the code will be redeemed with, and the digest of the state it
/// belongs to.
#[derive(Serialize, Deserialize)]
pub(crate) struct PendingFlow {
    v: u8,
    verifier: String,
    redirect_uri: String,
    state_digest: [u8; 32],
}

impl Drop for PendingFlow {
    fn drop(&mut self) {
        self.verifier.zeroize();
    }
}

impl fmt::Debug for PendingFlow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PendingFlow([redacted])")
    }
}

impl PendingFlow {
    pub(crate) fn new(verifier: String, redirect_uri: String, state: &StateDigest) -> Self {
        PendingFlow {
            v: 1,
            verifier,
            redirect_uri,
            state_digest: *state.as_bytes(),
        }
    }

    pub(crate) fn verifier(&self) -> &str {
        &self.verifier
    }

    pub(crate) fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    pub(crate) fn belongs_to(&self, state: &StateDigest) -> bool {
        &self.state_digest == state.as_bytes()
    }

    pub(crate) fn seal(&self) -> Option<SecretMaterial> {
        let bytes = Zeroizing::new(serde_json::to_vec(self).ok()?);
        SecretMaterial::new(bytes.to_vec()).ok()
    }

    pub(crate) fn open(material: &SecretMaterial) -> Option<Self> {
        let flow: PendingFlow = serde_json::from_slice(material.expose()).ok()?;
        (flow.v == 1).then_some(flow)
    }
}

/// The answer of `POST {webUrl}/login/oauth/access_token`, for a code or for a refresh.
#[derive(Deserialize)]
pub(crate) struct TokenAnswer {
    pub(crate) access_token: Option<String>,
    pub(crate) refresh_token: Option<String>,
    pub(crate) expires_in: Option<u64>,
    /// `bad_verification_code`, `bad_refresh_token`, `incorrect_client_credentials`, ...
    pub(crate) error: Option<String>,
}

impl Drop for TokenAnswer {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
    }
}

impl fmt::Debug for TokenAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TokenAnswer([redacted])")
    }
}

/// The answer of `GET {apiUrl}/user`: the two members that are read.
#[derive(Deserialize)]
pub(crate) struct GithubUser {
    pub(crate) id: u64,
    pub(crate) login: String,
}
