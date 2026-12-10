//! Why a request about people's own servers is refused, and the error the logic answers with.

use orch_core::{Classify, ErrorClass};

use crate::view::OwnReason;

/// Why a request about people's own MCP servers is refused (ADR 0046). The API gives each a status
/// and, where a client acts on it, a code. None holds a URL, a secret or another person's data.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum UserToolRefusal {
    /// `userToolServers.enabled` is false or absent, or this process serves no routes: the feature
    /// does not exist here (404).
    #[error("people's own MCP servers are not enabled in this deployment")]
    Off,
    /// No such server for this person: never added, deleted, or another person's (404).
    #[error("no such server")]
    NotFound,
    /// The person holds the most they may (409, `too_many_servers`).
    #[error("a person holds at most {limit} servers of their own; delete one first")]
    TooMany {
        /// The limit.
        limit: usize,
    },
    /// The server changed since the revision the request was based on was read (409,
    /// `stale_revision`).
    #[error("the server changed since it was read; read it again")]
    StaleRevision,
    /// The deployment keeps no credentials, and the request needs one kept (422,
    /// `credentials_not_kept`).
    #[error(
        "this deployment keeps no credentials: only a server that wants no authentication can be \
         added or changed to"
    )]
    NoCredentials,
    /// The egress guard refuses the URL (400, `url_refused`). `reason` is what a person is shown
    /// (`EgressRefusal::public_reason`): never the precise rule, never an address.
    #[error("{reason}")]
    UrlRefused {
        /// The reason a person is shown.
        reason: String,
    },
    /// The credential broker could not keep or remove a credential now (503, `broker_down`). The
    /// cause is in the log.
    #[error("the credential could not be kept or removed now; try again")]
    CredentialsUnavailable,
    /// The egress guard refused a URL the broker was about to fetch for the authorization (the
    /// server's metadata, its authorization server's, the token endpoint): the deployment's lists, or
    /// an address a connection may not be made to (422, `egress_refused`). `reason` is
    /// `EgressRefusal::public_reason`, the one sentence for every rule, never an address.
    #[error("{reason}")]
    EgressRefused {
        /// The reason a person is shown.
        reason: String,
    },
    /// This deployment has no address for the OAuth callback (`userToolServers.oauth.callbackUrl`, or
    /// `server.publicUrl`): an `oauth2` server cannot be authorized here (422, `oauth_not_configured`).
    #[error(
        "this deployment has no address for the OAuth callback, so a server cannot be authorized"
    )]
    OAuthNotConfigured,
    /// The authorization could not be started now: the server publishes no usable metadata, its
    /// authorization server does not answer or does not support PKCE, or the broker cannot reach its
    /// store (503, `authorization_unavailable`). The cause is in the log, by class and chain.
    #[error("the authorization could not be started now; try again")]
    AuthorizationUnavailable,
    /// A server of the person's own that cannot be attached to a thread now, because it is not
    /// `ready`: `reason` says why (422, `tool_server_needs_auth` for a call to action,
    /// `tool_server_unavailable` for a cause that clears by itself). A server that is not the
    /// person's, or does not exist, is not this: it is the same 422 an unknown id has, so that the
    /// answer does not tell whether another person has a server by that id.
    #[error("the server `{id}` cannot be attached now: {}", reason.sentence())]
    NotReady {
        /// The id the person sent: theirs, not a secret.
        id: String,
        /// Why it is not ready.
        reason: OwnReason,
    },
    /// Other requests kept changing the server under this one: an edit that did not name a revision
    /// read it again three times and lost each time, or an add found its own definition changed
    /// before it could connect it (503, `Retry-After: 1`, no code). The same as a thread's
    /// `AppError::Contended`, but the sentence is about the server and not a thread.
    #[error("the server is being changed by another request; try again")]
    Busy,
}

impl UserToolRefusal {
    /// The stable name a client acts on, where there is one.
    pub const fn code(&self) -> Option<&'static str> {
        match self {
            UserToolRefusal::Off | UserToolRefusal::NotFound => None,
            UserToolRefusal::TooMany { .. } => Some("too_many_servers"),
            UserToolRefusal::StaleRevision => Some("stale_revision"),
            UserToolRefusal::NoCredentials => Some("credentials_not_kept"),
            UserToolRefusal::UrlRefused { .. } => Some("url_refused"),
            UserToolRefusal::CredentialsUnavailable => Some("broker_down"),
            UserToolRefusal::EgressRefused { .. } => Some("egress_refused"),
            UserToolRefusal::OAuthNotConfigured => Some("oauth_not_configured"),
            UserToolRefusal::AuthorizationUnavailable => Some("authorization_unavailable"),
            UserToolRefusal::NotReady { reason, .. } => Some(reason.attach_code()),
            // a client waits and tries again; there is nothing else to act on
            UserToolRefusal::Busy => None,
        }
    }
}

impl Classify for UserToolRefusal {
    /// The class the API answers by. Matched here, in the crate that defines the enum, so a variant
    /// added later fails to compile until it has a class.
    fn class(&self) -> ErrorClass {
        match self {
            UserToolRefusal::Off | UserToolRefusal::NotFound => ErrorClass::NotFound,
            UserToolRefusal::UrlRefused { .. } => ErrorClass::Invalid,
            UserToolRefusal::TooMany { .. }
            | UserToolRefusal::StaleRevision
            | UserToolRefusal::NoCredentials
            | UserToolRefusal::EgressRefused { .. }
            | UserToolRefusal::NotReady { .. }
            | UserToolRefusal::OAuthNotConfigured => ErrorClass::Rejected,
            UserToolRefusal::CredentialsUnavailable | UserToolRefusal::AuthorizationUnavailable => {
                ErrorClass::Transient
            }
            UserToolRefusal::Busy => ErrorClass::Conflict,
        }
    }
}

/// What the logic of people's own servers answers with. The application maps each to its own error
/// and keeps the class: a [`Refused`](Self::Refused) is [`UserToolRefusal`], and the rest are the
/// application's own `Forbidden`, `Invalid`, `Unprocessable`, `Store` and `Internal`.
#[derive(Debug)]
pub enum UserToolError {
    /// A refusal of this feature.
    Refused(UserToolRefusal),
    /// The person lacks `tools.user.add`.
    NotPermitted,
    /// Something the person typed cannot be used (a name, header, scope, client id or secret).
    Invalid(String),
    /// The request is well formed and cannot be done (an id offered for attaching that is not one).
    Unprocessable(String),
    /// A storage failure.
    Store(orch_ports::StoreError),
    /// A broken invariant.
    Internal(String),
}

impl UserToolError {
    /// A broken invariant.
    pub fn internal(detail: impl Into<String>) -> Self {
        UserToolError::Internal(detail.into())
    }
}

impl From<UserToolRefusal> for UserToolError {
    fn from(refusal: UserToolRefusal) -> Self {
        UserToolError::Refused(refusal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The class of every refusal, written out beside the match that decides it.
    #[test]
    fn each_refusal_has_the_class_the_api_answers_by() {
        let reason = || "no".to_owned();
        for (refusal, class) in [
            (UserToolRefusal::Off, ErrorClass::NotFound),
            (UserToolRefusal::NotFound, ErrorClass::NotFound),
            (UserToolRefusal::TooMany { limit: 8 }, ErrorClass::Rejected),
            (UserToolRefusal::StaleRevision, ErrorClass::Rejected),
            (UserToolRefusal::NoCredentials, ErrorClass::Rejected),
            (
                UserToolRefusal::UrlRefused { reason: reason() },
                ErrorClass::Invalid,
            ),
            (
                UserToolRefusal::CredentialsUnavailable,
                ErrorClass::Transient,
            ),
            (
                UserToolRefusal::EgressRefused { reason: reason() },
                ErrorClass::Rejected,
            ),
            (UserToolRefusal::OAuthNotConfigured, ErrorClass::Rejected),
            (
                UserToolRefusal::AuthorizationUnavailable,
                ErrorClass::Transient,
            ),
            (
                UserToolRefusal::NotReady {
                    id: "u-abcdefghij".to_owned(),
                    reason: OwnReason::Reauthorize,
                },
                ErrorClass::Rejected,
            ),
            (UserToolRefusal::Busy, ErrorClass::Conflict),
        ] {
            assert_eq!(refusal.class(), class, "{refusal:?}");
        }
    }
}
