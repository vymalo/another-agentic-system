//! What a person types to add or change a server.

use std::fmt;

use orch_ports::{ServerRevision, ToolSecret, UserAuth};

/// What a person types to add a server (`POST /api/user-tool-servers`). `Debug` shows no URL and no
/// secret.
pub struct AddUserToolServer {
    /// The name the picker shows: 1 to 80 characters, one line.
    pub name: String,
    /// The server's MCP endpoint, as typed; the egress guard reads it.
    pub url: String,
    /// The kind of authentication.
    pub auth: UserAuth,
    /// The token (`bearer`) or the key (`api_key`): required for those two, refused for the others.
    pub secret: Option<ToolSecret>,
}

impl fmt::Debug for AddUserToolServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddUserToolServer")
            .field("name", &self.name)
            .field("auth", &self.auth)
            .field("secret", &self.secret)
            .finish_non_exhaustive()
    }
}

/// What a person changes (`PATCH /api/user-tool-servers/{id}`): every member is optional, at least
/// one is needed. `Debug` shows no URL and no secret.
#[derive(Default)]
pub struct EditUserToolServer {
    /// A new name. Keeps the credential.
    pub name: Option<String>,
    /// A new URL. The credential was issued for the old one, so it is revoked and the server is
    /// `added` again.
    pub url: Option<String>,
    /// A new kind or new parts of it. A change of kind, scopes or client id revokes the credential;
    /// a new header name keeps it.
    pub auth: Option<UserAuth>,
    /// A new token or key (re-keying), for a `bearer` or `api_key` server.
    pub secret: Option<ToolSecret>,
    /// The revision the edit is based on, from the listing: a server that changed since is
    /// [`UserToolRefusal::StaleRevision`]. Without it the edit applies to what the server is now.
    pub revision: Option<ServerRevision>,
}

impl fmt::Debug for EditUserToolServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EditUserToolServer")
            .field("name", &self.name)
            .field("auth", &self.auth)
            .field("secret", &self.secret)
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}
