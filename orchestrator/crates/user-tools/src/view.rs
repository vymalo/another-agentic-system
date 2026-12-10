//! What a person is told of their own servers.

use orch_ports::{
    EgressPolicy, ServerRevision, StoredServer, ToolServerStatus, UnavailableReason, UserAuth,
    UserToolServer, UserToolServerId, UserToolServerState, UserToolsMode,
};

/// Why a server is not `ready`: a closed list, so what the web shows is never built from a URL, an
/// address or an error message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OwnReason {
    /// `needs_auth`: the definition is saved and holds no credential yet (a key not given, an
    /// authorization not done).
    NotConnected,
    /// `needs_auth`: the credential ended (a refresh was refused, the server answered 401); the
    /// person gives a key or authorizes again.
    Reauthorize,
    /// `needs_auth`: the person disconnected it, or the authorization server revoked the grant.
    Disconnected,
    /// `unavailable`: the person's `tools.user.add` was taken away.
    NotPermitted,
    /// `unavailable`: today's egress lists refuse the server's address.
    EgressRefused,
    /// `unavailable`: the server wants a credential and this deployment keeps none.
    BrokerDown,
}

impl OwnReason {
    /// A sentence for a person that says why, for an attach that is refused. It holds no URL and no
    /// address.
    pub const fn sentence(self) -> &'static str {
        match self {
            OwnReason::NotConnected => "it has no key or authorization yet",
            OwnReason::Reauthorize => "its key or authorization ended; give it again",
            OwnReason::Disconnected => "it was disconnected; connect it again",
            OwnReason::NotPermitted => "you may not use servers of your own",
            OwnReason::EgressRefused => "this deployment does not allow connections to it",
            OwnReason::BrokerDown => "this deployment keeps no credentials",
        }
    }

    /// The `code` of the 422 that refuses an attach for this reason: `tool_server_needs_auth` when
    /// the person has something to do (give a key, authorize), `tool_server_unavailable` when a
    /// cause outside them has to clear.
    pub const fn attach_code(self) -> &'static str {
        match self {
            OwnReason::NotConnected | OwnReason::Reauthorize | OwnReason::Disconnected => {
                "tool_server_needs_auth"
            }
            OwnReason::NotPermitted | OwnReason::EgressRefused | OwnReason::BrokerDown => {
                "tool_server_unavailable"
            }
        }
    }

    /// The name the API writes.
    pub const fn as_str(self) -> &'static str {
        match self {
            OwnReason::NotConnected => "not_connected",
            OwnReason::Reauthorize => "reauthorize",
            OwnReason::Disconnected => "disconnected",
            OwnReason::NotPermitted => "not_permitted",
            OwnReason::EgressRefused => "egress_refused",
            OwnReason::BrokerDown => "broker_down",
        }
    }
}

/// One of the person's own servers as they are told of it: the definition, the revision to send back
/// with an edit, and what it is to the person now. **No secret** is in it, and `Debug` shows no path.
#[derive(Debug, Clone)]
pub struct OwnToolServer {
    server: UserToolServer,
    revision: ServerRevision,
    status: ToolServerStatus,
    reason: Option<OwnReason>,
}

impl OwnToolServer {
    /// The id, `u-` and ten characters.
    pub fn id(&self) -> &UserToolServerId {
        self.server.id()
    }

    /// The name the person gave.
    pub fn name(&self) -> &str {
        self.server.name()
    }

    /// The URL in its normal form: the person's own, shown back to them. It may hold a secret in its
    /// path; the answer carries `Cache-Control: no-store` and nothing logs it.
    pub fn url(&self) -> &str {
        self.server.url()
    }

    /// The kind of authentication: the header name, the scopes and the client id, never a secret.
    pub fn auth(&self) -> &UserAuth {
        self.server.auth()
    }

    /// Where the server is in the lifecycle of its credential.
    pub fn state(&self) -> UserToolServerState {
        self.server.state()
    }

    /// Whether a credential is kept for it (a key given, an authorization done). Not the credential.
    pub fn has_credential(&self) -> bool {
        self.server.credential().is_some()
    }

    /// The last four characters of the key the person typed, kept at the save that had it in hand;
    /// absent for a key shorter than twelve characters and for a server that holds no typed key.
    pub fn last4(&self) -> Option<&str> {
        self.server.last4()
    }

    /// The revision, to send back with an edit. Opaque: compare for equality only.
    pub fn revision(&self) -> ServerRevision {
        self.revision
    }

    /// `ready`, `needs_auth` or `unavailable`.
    pub fn status(&self) -> ToolServerStatus {
        self.status
    }

    /// Why it is not `ready`; `None` when it is.
    pub fn reason(&self) -> Option<OwnReason> {
        self.reason
    }
}

/// What a person's own servers read as, for a listing.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum OwnServers {
    /// The feature is off here: there is nothing to list.
    Off,
    /// The person's servers, sorted by name and then id.
    Listed(Vec<OwnToolServer>),
    /// A definition of the person's does not read back, so none can be listed: the store fails a
    /// listing as a whole for one such row (`Corrupt`), and the port names no id. The other servers
    /// are not lost; each can still be deleted by its id (`delete` reads nothing).
    Unreadable,
}

/// What the person is told of `stored`: status and reason from the definition and the deployment,
/// asking nobody (see [`UserToolService::list_own_tool_servers`](crate::UserToolService::list_own_tool_servers)).
pub(crate) fn describe(
    permitted: bool,
    mode: UserToolsMode,
    egress: &EgressPolicy,
    stored: StoredServer,
) -> OwnToolServer {
    let server = stored.server();
    let (status, reason) = if !permitted {
        (
            ToolServerStatus::Unavailable(UnavailableReason::NotPermitted),
            Some(OwnReason::NotPermitted),
        )
    } else if egress.check_url(server.url()).is_err() {
        (
            ToolServerStatus::Unavailable(UnavailableReason::EgressRefused),
            Some(OwnReason::EgressRefused),
        )
    } else if server.auth().needs_credential() && !mode.keeps_credentials() {
        (
            ToolServerStatus::Unavailable(UnavailableReason::BrokerDown),
            Some(OwnReason::BrokerDown),
        )
    } else {
        let reason = match server.state() {
            UserToolServerState::Connected => None,
            UserToolServerState::Added => Some(OwnReason::NotConnected),
            UserToolServerState::NeedsReauth => Some(OwnReason::Reauthorize),
            UserToolServerState::Revoked => Some(OwnReason::Disconnected),
        };
        (server.state().status(), reason)
    };
    OwnToolServer {
        revision: stored.revision(),
        server: stored.into_server(),
        status,
        reason,
    }
}
