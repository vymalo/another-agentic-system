//! What the logic of people's own MCP servers asks of the application that hosts it.

use orch_core::{Timestamp, UserId};
use orch_ports::{RedirectUri, UserToolPorts};

use crate::authorize::AuthorizeLocks;

/// The application behind [`UserToolService`](crate::UserToolService): its ports, its clock and id
/// source, the address of the OAuth callback and the table of authorization locks. `orch-app`
/// implements it for `App<P>` by delegating to what `App` already has.
///
/// Nothing here names a driver type: the ports are the [`UserToolPorts`] bundle.
pub trait UserToolHost: Send + Sync {
    /// The ports of people's own servers, held together.
    type Tools: UserToolPorts;

    /// The ports of people's own servers.
    fn user_tools(&self) -> &Self::Tools;

    /// The time now, from the application's clock.
    fn now(&self) -> Timestamp;

    /// 16 unpredictable bytes, from the application's id source: the entropy of a new server's id.
    fn new_token_bytes(&self) -> [u8; 16];

    /// Where the browser comes back to after a person authorizes a server, if the deployment has
    /// said.
    fn oauth_redirect(&self) -> Option<&RedirectUri>;

    /// The locks that keep one authorization of a server at a time in this process. The host owns
    /// the table, so that it lives as long as the application does.
    fn authorize_locks(&self) -> &AuthorizeLocks;
}

/// Who asks, as the logic needs to know: the person and whether they hold `tools.user.add`. The
/// application decides the second from its roles before it calls.
#[derive(Debug, Clone, Copy)]
pub struct Person<'a> {
    user: &'a UserId,
    may_add: bool,
}

impl<'a> Person<'a> {
    /// A person and whether they may add servers of their own.
    pub const fn new(user: &'a UserId, may_add: bool) -> Self {
        Person { user, may_add }
    }

    /// The person.
    pub const fn user(&self) -> &'a UserId {
        self.user
    }

    /// Whether they hold `tools.user.add`.
    pub const fn may_add(&self) -> bool {
        self.may_add
    }
}
