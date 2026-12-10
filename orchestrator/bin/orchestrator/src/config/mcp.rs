//! The MCP surface (ADR 0019): the per-user token rules.

use orch_config::AuthMode;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use orch_core::{AccountId, MAX_ACCOUNT_ID_LEN, UserId};
use secrecy::{ExposeSecret as _, SecretString};

use super::agents::TokenSpec;
use super::auth::AuthSettings;
use super::defaults::MIN_MCP_TOKEN_BYTES;
use super::error::ConfigError;

/// The longest user of a tokens-file entry under a claim other than `email` and `sub`, in bytes
/// of the id [`UserId::new`] makes (trimmed, lower-cased). The JWT path puts no bound on a claim, so
/// this is ours: 256 holds an e-mail address (at most 254, RFC 5321), the longest value a common
/// claim yields (`preferred_username`, `upn`; an `oid` is 36), and keeps a pasted blob out of the
/// logs, headers and rows a user is written to. A person whose claim is longer cannot start a job
/// over `/mcp`, and the refusal is at start, not at a call.
pub(super) const MAX_MCP_USER_BYTES: usize = 256;

/// What kind of id the people of this deployment have, so what a tokens-file `user` must be to
/// name the same person a token's claim names (ADR 0108, ANR-1163, ANR-1186).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum McpUserRule {
    /// An e-mail address (it has an `@`): `userClaim: email`, a mode that also reads the identity
    /// header (some people are then an e-mail for an id), or no JWT settings at all.
    Email,
    /// The identity provider's `sub`, an [`AccountId`]: `userClaim: sub` in a mode that reads no
    /// header. The meter answers this person.
    Sub,
    /// Whatever any other claim yields (`preferred_username`, `oid`, ...), as the JWT path takes
    /// it: not blank, no control character, at most [`MAX_MCP_USER_BYTES`]. No `@` rule and no
    /// alphabet. Such a job is leased when the id is an [`AccountId`] and never metered, since the
    /// meter requires `userClaim: sub` (ADR 0108).
    Claim,
}

/// The [`McpUserRule`] of the deployment: from the mode (a header gives e-mail addresses) and
/// `auth.jwt.userClaim`, by the same test as the meter's in `orch-config`'s rules.
pub(super) fn mcp_user_rule(auth: &AuthSettings) -> McpUserRule {
    if auth.mode.reads_header() {
        return McpUserRule::Email;
    }
    // The edge names a person by the provider's `sub`, and there is no token to read a claim from.
    if auth.mode == AuthMode::Edge {
        return McpUserRule::Sub;
    }
    match auth.jwt.as_ref().map(|jwt| jwt.user_claim.as_str()) {
        None | Some("email") => McpUserRule::Email,
        Some("sub") => McpUserRule::Sub,
        Some(_) => McpUserRule::Claim,
    }
}

/// Whether `name` is the shape of an environment variable's name, `[A-Z_][A-Z0-9_]*`: the only
/// kind of text of a tokens-file entry that an error may show.
pub(super) fn is_env_var_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_uppercase() || b == b'_')
        && bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// `MCP_TOKENS_FILE`: the YAML list, with each token read from the variable its `tokenEnv` names.
/// A user may appear more than once (a rotation); a token may belong to one user only.
///
/// A job started over `/mcp` belongs to the token's user, so that user is the kind of person the
/// deployment has, by `rule` ([`McpUserRule`]): an e-mail address; under `auth.jwt.userClaim: sub`
/// an account id of the platform's alphabet `[A-Za-z0-9._:/-]{1,128}` as [`UserId::new`] makes it
/// (trimmed and lower-cased), which is what [`AccountId`] checks (ADR 0108); under any other claim
/// what the JWT path takes of it, so the user equals the [`UserId`] the person's token gives
/// (ANR-1186). The other kind is refused, naming the entry's position (the first is entry 1) and
/// never the user's value.
pub(super) fn parse_mcp_tokens(
    path: Option<String>,
    rule: McpUserRule,
    env: &impl Fn(&str) -> Option<String>,
    read: &impl Fn(&Path) -> io::Result<String>,
) -> Result<Vec<(UserId, BTreeSet<orch_ports::Role>, SecretString)>, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        var: "MCP_TOKENS_FILE",
        reason,
    };
    let path = PathBuf::from(path.ok_or(ConfigError::Missing("MCP_TOKENS_FILE"))?);
    let text = read(&path).map_err(|source| ConfigError::McpTokensFileRead {
        path: path.clone(),
        source,
    })?;
    let specs: Option<Vec<TokenSpec>> = serde_norway::from_str(&text).map_err(|e| {
        invalid(format!(
            "{} is not a list of {{user, tokenEnv, role?}}: {e}",
            path.display()
        ))
    })?;
    let specs = specs.unwrap_or_default();
    if specs.is_empty() {
        return Err(invalid(format!("{} lists no tokens", path.display())));
    }
    let mut tokens: Vec<(UserId, BTreeSet<orch_ports::Role>, SecretString)> =
        Vec::with_capacity(specs.len());
    for (index, spec) in specs.into_iter().enumerate() {
        // The position a person reads: the first entry is entry 1.
        let entry = index + 1;
        let user = spec.user.trim();
        // Every rule: the user is somebody, as the JWT path takes a user claim (not blank, no
        // control character in the whole value). A user that is not is refused before any other
        // rule looks at it.
        if user.is_empty() || spec.user.chars().any(char::is_control) {
            return Err(invalid(format!(
                "the user of entry {entry} must not be blank or hold a control character"
            )));
        }
        match rule {
            McpUserRule::Sub => {
                if AccountId::of_user(&UserId::new(user)).is_err() {
                    return Err(invalid(format!(
                        "the user of entry {entry} must be the identity provider's sub (auth.jwt.userClaim \
                         is sub): 1 to {MAX_ACCOUNT_ID_LEN} letters, digits, '.', '_', ':', '/' or '-', and no '@' \
                         (ADR 0108)"
                    )));
                }
            }
            McpUserRule::Claim => {
                // The JWT path looks at the whole claim for a control character, then trims.
                let id = UserId::new(&spec.user);
                if id.as_str().len() > MAX_MCP_USER_BYTES {
                    return Err(invalid(format!(
                        "the user of entry {entry} must be what the token's auth.jwt.userClaim yields: \
                         not blank, no control character, at most {MAX_MCP_USER_BYTES} bytes \
                         (a numeric value is quoted in YAML)"
                    )));
                }
            }
            McpUserRule::Email => {
                if !user.contains('@') {
                    return Err(invalid(format!(
                        "the user of entry {entry} must be the e-mail address the jobs belong to"
                    )));
                }
            }
        }
        let var = spec.token_env.trim();
        if var.is_empty() {
            return Err(invalid(format!("the tokenEnv of entry {entry} is empty")));
        }
        // Only a name is ever printed: a token pasted where the name goes is refused unshown.
        if !is_env_var_name(var) {
            return Err(invalid(format!(
                "the tokenEnv of entry {entry} is not the name of an environment variable \
                 (capital letters, digits and '_', not starting with a digit)"
            )));
        }
        let token = env(var)
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| ConfigError::McpTokenEnvMissing {
                entry,
                var: var.to_owned(),
            })?;
        if token.len() < MIN_MCP_TOKEN_BYTES {
            return Err(invalid(format!(
                "the token of entry {entry} (in {var}) is shorter than {MIN_MCP_TOKEN_BYTES} bytes; \
                 generate one with `openssl rand -base64 32`"
            )));
        }
        let user = UserId::new(user);
        if let Some(first) = tokens
            .iter()
            .position(|(.., t)| t.expose_secret() == token.as_str())
        {
            return Err(invalid(format!(
                "the same token is configured for entry {} and for entry {entry}",
                first + 1
            )));
        }
        let roles = match spec.role.as_deref().map(str::trim) {
            None => BTreeSet::new(),
            Some("") => return Err(invalid(format!("the role of entry {entry} is empty"))),
            Some(role) => BTreeSet::from([orch_ports::Role::new(role)]),
        };
        tokens.push((user, roles, SecretString::from(token)));
    }
    Ok(tokens)
}
