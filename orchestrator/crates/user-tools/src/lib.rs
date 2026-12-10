//! People's own MCP servers: what the application does with their definitions and with the credential
//! broker (ADR 0046, slice 4b). The HTTP routes call these methods and nothing else; no handler is
//! given a port.
//!
//! # Who may
//!
//! - **Add**, **edit** and **authorize** need `tools.user.add`, granted to no role by default
//!   (`Permission::ToolsUserAdd`). The OAuth **callback** needs no person at all: the browser that
//!   comes back to it carries no session, and the person is found by the `state` alone (see below).
//! - **List** one's own needs no permission of its own. A person whose permission was taken away sees
//!   their servers as `unavailable` with the reason `not_permitted`.
//! - **Delete** needs no permission either, so a person whose permission was taken away can still
//!   remove what they added and free the places they hold.
//! - Every call is the owner's alone: another person's server is not there (`NotFound`), whatever the
//!   caller's roles (ADR 0039).
//! - Every call first asks the deployment's mode (`UserToolPorts::mode`): `Off` is
//!   [`UserToolRefusal::Off`], never a store error, because the refusing store of an `Off` deployment
//!   fails even a read (ADR 0046, departures 67 and 78).
//!
//! # The order of writes around the broker
//!
//! The broker reads the definition it works for from the store when it **keeps** a secret, so the
//! definition is written first and the credential after it; the definition names the credential only
//! once the broker has kept it (slice 2's open point 2). `revoke` reads no definition (departure 21).
//!
//! ```text
//! add    none           insert(connected)
//!        oauth2         insert(added)                          the person authorizes (below)
//!        bearer/api_key insert(added), store, replace(connected, credential)
//!                       a failed store takes the definition back (after a best-effort revoke, since the
//!                       broker may have kept the key); a failed replace revokes what was kept
//! edit   name, header   replace
//!        re-key         (read the revision again), store, replace(connected, credential)
//!                       one write when nothing else changed; a replace that loses to another writer
//!                       forgets the key when the definition names no credential now
//!        url, kind,     replace(added, no credential), revoke, then store and replace(connected)
//!        scopes, client when a secret came with it
//! delete                revoke (Full, a kind with a credential), delete
//!                       in WithoutCredentials the definition is deleted and revoke is not called
//! authorize             begin_oauth, then the state is kept (the pending authorizations)
//! callback              take the state (once), complete_oauth, replace(connected, credential)
//!                       a callback that cannot finish leaves the server as it was
//! ```
//!
//! **A write that can lose a race comes before a write that cannot be taken back.** An edit that moves
//! a server writes the definition (a compare-and-swap on the revision it read) *before* it revokes, so
//! a store that fails, a writer that got in first or a request that is dropped never leaves a server
//! that says `connected` with a credential the broker no longer has. What the compare-and-swap leaves
//! behind when the revoke then fails is a server that says `added` and names no credential, with a
//! sealed record that is bound to the old URL or grant, is not lent and is forgotten by the next key
//! or the delete. A delete is the other way round, revoke first: a failed revoke leaves the definition
//! to try again.
//!
//! # Authorizing an `oauth2` server
//!
//! ```text
//! person ── authorize ──▶ begin_oauth(owner, server, redirect) ─▶ authorize_url, state, expires_at
//!                         pending.put(state ↦ owner, server, expires_at)      the person is sent to the URL
//! browser ── callback (code, state, iss | error) ──▶ pending.take(state)      once; unknown, used or ended: nothing
//!                         complete_oauth(owner, server, state, code, iss)     the broker checks `iss` (RFC 9207)
//!                         replace(connected, credential) on the revision it read
//! ```
//!
//! **The callback is not a person's request.** The browser that reaches it is the system browser on
//! the desktop and the in-app tab on mobile; it carries neither the app's bearer token nor the web's
//! cookie (ADR 0047). Who the person is comes from the `state`, kept at `authorize` as `state ↦ (owner,
//! server, until)` and **taken once** (the PKCE verifier stays in the broker). So
//! [`UserToolService::finish_user_tool_authorization`] takes no a requester, answers with an
//! [`AuthorizationOutcome`] (a page, never a problem), and does not look at `tools.user.add` again:
//! the permission was checked when the flow began, the flow lives for minutes, and a person who has
//! lost it sees their servers `unavailable` (`not_permitted`) at the next listing.
//!
//! **The state is spent by the first callback that finds it**, whatever comes of it: a callback with
//! `error=` (the person declined), with no `code`, whose exchange fails or whose `iss` the broker
//! refuses is over, and the person begins again. What the authorization server wrote in `error` or
//! `error_description`, and the `code`, the `state` and the `iss`, are never read into a message, a
//! log line or a page.
//!
//! # What is checked, and when
//!
//! Everything a person typed is checked **before any write**: the name, the URL (the egress guard's
//! `check_url`, so a refusal is the guard's `public_reason` and never the precise rule, ADR 0046
//! departure 17), the header, the scopes, and the secret (printable ASCII, no space at either end,
//! at most [`MAX_USER_SECRET_BYTES`]). The broker has no "invalid input" class (departure 33), so
//! nothing it cannot take is sent to it. The check of the URL is the **shape** of it and the lists;
//! what a name resolves to is judged by the broker at each connection, and the DNS is not asked here.
//!
//! # What is never in an answer, an error or a log line
//!
//! The secret. It is a `ToolSecret` from the moment the route has it: its `Debug` prints
//! `<redacted>`, it is wiped when dropped, and none of the types here prints it or the URL (a path can
//! carry a secret). The errors name no URL; the cause of a broker failure is logged by its class and
//! its chain, which the port promises holds no secret.
//!
//! # How it is split from the application
//!
//! This crate holds the logic and none of the application: [`UserToolService`] runs it over a
//! [`UserToolHost`], the narrow trait `orch-app` implements for `App<P>` (the ports, the clock, the id
//! source, the callback address and the table of authorization locks). The application decides who may
//! (`tools.user.add`) and passes a [`Person`]. Every answer is a [`UserToolError`], which the
//! application maps to its own `AppError` without changing the class.

mod authorize;
mod host;
mod refusal;
mod requests;
mod service;
mod tool_servers;
mod view;

pub use authorize::{
    AuthorizationOutcome, AuthorizeGuard, AuthorizeLocks, MAX_CALLBACK_CODE_BYTES, OAuthCallback,
    StartedAuthorization,
};
pub use host::{Person, UserToolHost};
pub use refusal::{UserToolError, UserToolRefusal};
pub use requests::{AddUserToolServer, EditUserToolServer};
pub use service::{UserToolService, is_own_server_id};
pub use tool_servers::{EVERY_AGENT, THREAD_TOOLS_KEY, ToolServerInfo};
pub use view::{OwnReason, OwnServers, OwnToolServer};

/// The longest secret a person may type, in bytes. The broker seals it with the server's URL in a
/// record of at most 16 KiB, so this leaves the room.
pub const MAX_USER_SECRET_BYTES: usize = 4 * 1024;

/// How many times an edit that did not name a revision reads the definition again after another
/// writer changed it between its read and its write.
pub(crate) const EDIT_ATTEMPTS: usize = 3;

/// How many ids are tried when a generated one is taken (51 bits: it is a matter of luck).
pub(crate) const ID_ATTEMPTS: usize = 3;
