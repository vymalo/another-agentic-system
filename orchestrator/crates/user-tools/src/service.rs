//! The methods behind the routes: list, attach checks, add, edit and delete. The order of writes
//! around the broker is in the crate's docs.

use std::collections::BTreeSet;

use orch_core::{Classify, report};
use orch_ports::CredentialBroker;
use orch_ports::{
    CredentialError, EgressPolicy, EgressTarget, MIN_SCRUBBABLE_SECRET_BYTES, ServerRevision,
    StoreError, StoredServer, ToolSecret, UserAuth, UserToolPorts, UserToolServer,
    UserToolServerId, UserToolServerState, UserToolServerStore, UserToolServerStoreError,
    UserToolsMode, last4_of,
};

use crate::host::{Person, UserToolHost};
use crate::refusal::{UserToolError, UserToolRefusal};
use crate::requests::{AddUserToolServer, EditUserToolServer};
use crate::view::{OwnServers, OwnToolServer, describe};
use crate::{EDIT_ATTEMPTS, ID_ATTEMPTS, MAX_USER_SECRET_BYTES};

/// The logic of people's own MCP servers, over the host that holds the ports. A value is a borrow of
/// the host: make one per call.
pub struct UserToolService<'a, H: UserToolHost> {
    pub(crate) host: &'a H,
}

impl<'a, H: UserToolHost> UserToolService<'a, H> {
    /// The service over `host`.
    pub const fn new(host: &'a H) -> Self {
        UserToolService { host }
    }

    pub(crate) fn user_tools(&self) -> &'a H::Tools {
        self.host.user_tools()
    }
}

impl<H: UserToolHost> UserToolService<'_, H> {
    /// The person's own servers, with what each is to them now (ADR 0046, decisions 2 and 4). It
    /// needs no permission; the route adds its own (`thread.write` for the picker).
    ///
    /// The status is computed from the definition and the deployment and **asks nobody**: no lease
    /// (a lease refreshes a token and would put a network call to an authorization server in every
    /// listing, for up to eight servers). The broker marks `needs_reauth` itself when it learns a
    /// grant ended, and the relay does when the broker says a credential ended or the server answers 401 or
    /// 403 (slice 5a); this is the state it reads.
    ///
    /// | Condition, first that holds | `status` | `reason` |
    /// |---|---|---|
    /// | the person lacks `tools.user.add` | `unavailable` | `not_permitted` |
    /// | today's egress lists refuse the URL | `unavailable` | `egress_refused` |
    /// | a credential kind, and no credentials are kept here | `unavailable` | `broker_down` |
    /// | state `connected` | `ready` | |
    /// | state `added` | `needs_auth` | `not_connected` |
    /// | state `needs_reauth` | `needs_auth` | `reauthorize` |
    /// | state `revoked` | `needs_auth` | `disconnected` |
    ///
    /// # Errors
    /// [`UserToolError::Store`] when the definitions cannot be read now.
    pub async fn list_own_tool_servers(
        &self,
        who: &Person<'_>,
    ) -> Result<OwnServers, UserToolError> {
        let ports = self.user_tools();
        let mode = ports.mode();
        if !mode.is_enabled() {
            return Ok(OwnServers::Off);
        }
        let permitted = who.may_add();
        match ports.servers().list(who.user()).await {
            Ok(rows) => {
                let mut servers: Vec<OwnToolServer> = rows
                    .into_iter()
                    .map(|stored| describe(permitted, mode, ports.egress(), stored))
                    .collect();
                servers.sort_by_cached_key(|s| (s.name().to_lowercase(), s.id().clone()));
                Ok(OwnServers::Listed(servers))
            }
            Err(UserToolServerStoreError::Corrupt(_)) => {
                tracing::warn!(
                    "a definition of a person's own MCP server does not read back; none of theirs \
                     is listed until it is deleted by its id"
                );
                Ok(OwnServers::Unreadable)
            }
            Err(e) => Err(store_error(e)),
        }
    }

    /// Whether the server `id` may be attached to a thread of `owner`, whose request is `who`:
    /// the thread's **owner** has a server of that id and it is `ready` for them now (ADR 0046,
    /// decision 4). Asks nobody but the definitions: no lease, which would refresh a token for an
    /// attach.
    ///
    /// A server that is not the owner's, one that does not exist, a malformed id and a deployment
    /// that has the feature off are all [`UserToolError::Unprocessable`] with the sentence an unknown id
    /// has, so the answer does not tell whether somebody else has a server by that id. One of the
    /// owner's that is not `ready` is [`UserToolRefusal::NotReady`] with the reason the picker
    /// shows.
    pub async fn check_own_attach(
        &self,
        who: &Person<'_>,
        owner: &orch_core::UserId,
        id: &str,
    ) -> Result<(), UserToolError> {
        let unknown =
            || UserToolError::Unprocessable(format!("no server `{id}` is offered for attaching"));
        let ports = self.user_tools();
        let mode = ports.mode();
        if !mode.is_enabled() {
            return Err(unknown());
        }
        let Ok(server) = UserToolServerId::parse(id) else {
            return Err(unknown());
        };
        let Some(stored) = ports
            .servers()
            .get(owner, &server)
            .await
            .map_err(store_error)?
        else {
            return Err(unknown());
        };
        let own = describe(who.may_add(), mode, ports.egress(), stored);
        match own.reason() {
            None => Ok(()),
            Some(reason) => Err(UserToolRefusal::NotReady {
                id: id.to_owned(),
                reason,
            }
            .into()),
        }
    }

    /// Whether `owner` has a server of the id `id` (ADR 0046, decision 4: a fork carries the servers
    /// its new owner owns). Ownership is having the definition, not being `ready`: a server that
    /// needs a new key is still the person's, and is carried. A feature that is off, a malformed id
    /// and a server that is gone are `false`.
    ///
    /// # Errors
    /// [`UserToolError::Store`] when the definitions cannot be read now: a fork that could not be sure
    /// fails and is made again, rather than carrying a server it may not own or dropping one it does.
    pub async fn owns_user_tool_server(
        &self,
        owner: &orch_core::UserId,
        id: &str,
    ) -> Result<bool, UserToolError> {
        let ports = self.user_tools();
        if !ports.mode().is_enabled() {
            return Ok(false);
        }
        let Ok(server) = UserToolServerId::parse(id) else {
            return Ok(false);
        };
        Ok(ports
            .servers()
            .get(owner, &server)
            .await
            .map_err(store_error)?
            .is_some())
    }

    /// Adds a server of the person's own (`POST /api/user-tool-servers`). Needs `tools.user.add`.
    ///
    /// Everything is checked before the first write; then the order of the module's docs. A `none`
    /// server is `connected` at once; an `oauth2` server is `added` and waits for the person to
    /// authorize (slice 4c); a `bearer` or `api_key` server is `added`, its secret goes to the broker,
    /// and the definition is replaced as `connected` with the reference the broker gave. **A failed
    /// `store` takes the definition back** (after a best-effort `revoke`: a `put` that committed and
    /// whose answer was lost has kept the secret), so a failed add leaves nothing and costs no place
    /// **when the request runs to its end**: the route runs this in a task of its own, so that a
    /// client that hangs up or a timeout does not stop it between two writes. A `replace` that fails
    /// after a successful `store` revokes what was kept and leaves the definition `added`, which its
    /// owner deletes or re-keys.
    ///
    /// # Errors
    /// [`UserToolRefusal::Off`]; [`UserToolError::NotPermitted`] without the permission;
    /// [`UserToolError::Invalid`] for a name, header, scope, client id or secret that cannot be used, a
    /// secret missing for a `bearer` or `api_key` server or given for another kind;
    /// [`UserToolRefusal::UrlRefused`]; [`UserToolRefusal::NoCredentials`];
    /// [`UserToolRefusal::TooMany`]; [`UserToolRefusal::CredentialsUnavailable`];
    /// [`UserToolRefusal::Busy`]; [`UserToolError::Store`].
    pub async fn add_user_tool_server(
        &self,
        who: &Person<'_>,
        request: AddUserToolServer,
    ) -> Result<OwnToolServer, UserToolError> {
        let mode = self.enabled_user_tools()?;
        self.require_add_own(who)?;
        let ports = self.user_tools();
        let owner = who.user();
        let AddUserToolServer {
            name,
            url,
            auth,
            secret,
        } = request;

        // everything the person typed, before any write
        let target = check_url(ports.egress(), &url)?;
        auth.validate()
            .map_err(|e| UserToolError::Invalid(e.to_string()))?;
        match (&secret, takes_secret(&auth)) {
            (Some(secret), true) => check_secret(secret)?,
            (None, true) => {
                return Err(UserToolError::Invalid(
                    "a bearer or api_key server needs its secret".to_owned(),
                ));
            }
            (Some(_), false) => return Err(secret_not_for_kind()),
            (None, false) => {}
        }
        if auth.needs_credential() && !mode.keeps_credentials() {
            return Err(UserToolRefusal::NoCredentials.into());
        }

        // a `none` server has nothing to wait for
        let first_state = if auth.needs_credential() {
            UserToolServerState::Added
        } else {
            UserToolServerState::Connected
        };
        let mut inserted = None;
        for _ in 0..ID_ATTEMPTS {
            let id = UserToolServerId::from_entropy(self.host.new_token_bytes());
            let server = UserToolServer::new(id, &name, &target, auth.clone())
                .map_err(|e| UserToolError::Invalid(e.to_string()))?
                .with_state(first_state);
            match ports.servers().insert(owner, &server).await {
                Ok(revision) => {
                    inserted = Some((server, revision));
                    break;
                }
                Err(UserToolServerStoreError::Exists) => {}
                Err(e) => return Err(store_error(e)),
            }
        }
        let Some((server, revision)) = inserted else {
            return Err(UserToolError::internal(
                "a generated server id was taken three times",
            ));
        };

        let Some(secret) = secret else {
            return Ok(describe(
                true,
                mode,
                ports.egress(),
                StoredServer::new(server, revision),
            ));
        };
        let last4 = last4_of(&secret);
        match ports.broker().store(owner, server.id(), &secret).await {
            Ok(credential) => {
                let connected = server
                    .clone()
                    .with_state(UserToolServerState::Connected)
                    .with_credential(credential)
                    .with_last4(last4);
                match ports.servers().replace(owner, &connected, revision).await {
                    Ok(revision) => Ok(describe(
                        true,
                        mode,
                        ports.egress(),
                        StoredServer::new(connected, revision),
                    )),
                    Err(e) => {
                        // the person removed or changed it in the milliseconds since the insert, or
                        // the store failed: the credential has no definition that names it
                        self.forget_unnamed(
                            owner,
                            server.id(),
                            "a credential kept for a server whose add did not finish",
                        )
                        .await;
                        Err(match e {
                            UserToolServerStoreError::Conflict => UserToolRefusal::Busy.into(),
                            other => store_error(other),
                        })
                    }
                }
            }
            Err(e) => {
                // a store that failed may still have kept the secret (a `put` that committed and
                // whose answer was lost): forget it before the definition that would be its only
                // name goes. `Unknown` is "no such server", and kept nothing
                if may_have_kept(&e) {
                    self.forget_unnamed(
                        owner,
                        server.id(),
                        "a credential a failed store may have kept",
                    )
                    .await;
                }
                // take the definition back, so the failed add costs no place and a retry does not
                // leave two
                if let Err(e) = ports.servers().delete(owner, server.id(), None).await {
                    tracing::warn!(
                        error = %report(&e),
                        "a server whose credential could not be kept could not be taken back; it stays `added` and its owner can delete it"
                    );
                }
                Err(credentials_failure("store", &e))
            }
        }
    }

    /// Changes a server of the person's own (`PATCH /api/user-tool-servers/{id}`). Needs
    /// `tools.user.add`.
    ///
    /// | The edit | Writes |
    /// |---|---|
    /// | a name, or the header of an `api_key` | `replace`; the credential is kept |
    /// | a secret, nothing else that matters | the revision read again, `store`, then `replace` as `connected` |
    /// | a URL, a kind, the scopes or the client id | `replace` as `added` with no credential, then `revoke`, then (with a secret) `store` and `replace` as `connected` |
    ///
    /// **The `replace` of a move comes first**, as a compare-and-swap on the revision that was read,
    /// so that an edit that loses a race or whose write fails has revoked nothing: the server still
    /// says `connected` and its credential is still there. A `revoke` that fails after it leaves the
    /// server `added` with no credential named (the sealed record that is left is not lent and the
    /// next key or the delete forgets it) and the answer is [`UserToolRefusal::CredentialsUnavailable`].
    /// A change to `none` makes the server `connected`.
    ///
    /// With `edit.revision` the edit is refused when the server changed since; without it the edit
    /// applies to the server as it is, read again up to three times when the broker or another request
    /// wrote in between ([`UserToolRefusal::Busy`] after). **Once the edit has written the definition
    /// its revision is spent**: a later conflict reads the server again and finishes the edit, and
    /// is never [`UserToolRefusal::StaleRevision`] over a move that was made.
    ///
    /// A new key replaces the old one in the broker, in place and for good: a key is kept only when
    /// the revision is still the one this pass read. When the compare and swap then finds the
    /// definition changed, the definition is read again: if it still names a credential the key
    /// stays (it may be `connected` and rely on it; the next pass keeps it again), and if it names
    /// none (another request moved the server) or is gone the key is forgotten, best effort.
    ///
    /// # Errors
    /// As [`add_user_tool_server`](Self::add_user_tool_server), and [`UserToolRefusal::NotFound`] for
    /// an id that is not the person's, [`UserToolRefusal::StaleRevision`], and
    /// [`UserToolError::Invalid`] for an edit that changes nothing.
    pub async fn edit_user_tool_server(
        &self,
        who: &Person<'_>,
        id: &str,
        edit: EditUserToolServer,
    ) -> Result<OwnToolServer, UserToolError> {
        let mode = self.enabled_user_tools()?;
        self.require_add_own(who)?;
        let id = parse_id(id)?;
        let ports = self.user_tools();
        let EditUserToolServer {
            name,
            url,
            auth,
            secret,
            revision,
        } = edit;
        if name.is_none() && url.is_none() && auth.is_none() && secret.is_none() {
            return Err(UserToolError::Invalid(
                "nothing to change: give a name, a url, an auth or a secret".to_owned(),
            ));
        }

        // everything the person typed, before any read or write
        let target = url
            .as_deref()
            .map(|url| check_url(ports.egress(), url))
            .transpose()?;
        if let Some(auth) = &auth {
            auth.validate()
                .map_err(|e| UserToolError::Invalid(e.to_string()))?;
            if auth.needs_credential() && !mode.keeps_credentials() {
                return Err(UserToolRefusal::NoCredentials.into());
            }
        }
        if let Some(secret) = &secret {
            check_secret(secret)?;
        }

        let plan = EditPlan {
            mode,
            id,
            name,
            target,
            auth,
            secret,
        };
        let mut revision = revision;
        for _ in 0..EDIT_ATTEMPTS {
            let stored = match ports.servers().get(who.user(), &plan.id).await {
                Ok(Some(stored)) => stored,
                Ok(None) => return Err(UserToolRefusal::NotFound.into()),
                Err(e) => return Err(store_error(e)),
            };
            if revision.is_some_and(|expected| expected != stored.revision()) {
                return Err(UserToolRefusal::StaleRevision.into());
            }
            match self.edit_once(who.user(), &plan, stored).await? {
                Pass::Done(view) => return Ok(*view),
                Pass::Lost { written: true } => {
                    // the edit's own write spent the revision the person named: finish the edit on
                    // the server as it is now
                    revision = None;
                }
                // a revision the person named is the one they read: it is stale now
                Pass::Lost { written: false } if revision.is_some() => {
                    return Err(UserToolRefusal::StaleRevision.into());
                }
                Pass::Lost { written: false } => {}
            }
        }
        Err(UserToolRefusal::Busy.into())
    }

    /// Deletes a server of the person's own (`DELETE /api/user-tool-servers/{id}`). Needs **no**
    /// permission: a person whose `tools.user.add` was taken away can still remove what they added.
    ///
    /// In `Full` it is **revoke, then delete** for a kind that holds a credential, and a revoke that
    /// fails aborts the delete (the definition stays to try again, and one deleted first would leave a
    /// sealed credential that nothing names). In
    /// `WithoutCredentials` the broker refuses everything and the person must still be able to free
    /// the place: the definition is deleted and `revoke` is not called; a sealed credential, if one
    /// is left, is never lent (ADR 0046, departure 77). A definition that does not read back is
    /// deleted by its id as well, and its credential, if any, revoked, since its kind is not known.
    ///
    /// # Errors
    /// [`UserToolRefusal::Off`], [`UserToolRefusal::NotFound`] (also the second time),
    /// [`UserToolRefusal::StaleRevision`] when `expected` is given and the definition is at another
    /// revision (nothing is revoked or deleted), [`UserToolRefusal::CredentialsUnavailable`],
    /// [`UserToolError::Store`].
    ///
    /// `expected` is the revision the person's last read gave. It is checked on the definition as
    /// read here, before the revoke, and again by the store's **compare and delete**, in one step
    /// with the removal: an edit that lands in between is [`UserToolRefusal::StaleRevision`], and
    /// nothing is deleted (the credential may have been revoked by then, and the server then wants
    /// its credential again). Without `expected` the delete is of the revision read here: an edit
    /// that lands after the read makes the service read again, a few times, and then
    /// [`UserToolRefusal::Busy`]; the revoke runs again for the new definition. A definition that does
    /// not read back has no revision to compare and is deleted by its id.
    pub async fn delete_user_tool_server(
        &self,
        who: &Person<'_>,
        id: &str,
        expected: Option<ServerRevision>,
    ) -> Result<(), UserToolError> {
        let mode = self.enabled_user_tools()?;
        let id = parse_id(id)?;
        let ports = self.user_tools();
        let owner = who.user();
        for _ in 0..EDIT_ATTEMPTS {
            let (holds_credential, read) = match ports.servers().get(owner, &id).await {
                Ok(Some(stored)) => {
                    if expected.is_some_and(|revision| revision != stored.revision()) {
                        return Err(UserToolRefusal::StaleRevision.into());
                    }
                    (
                        stored.server().auth().needs_credential(),
                        Some(stored.revision()),
                    )
                }
                Ok(None) => return Err(UserToolRefusal::NotFound.into()),
                // by its id: the kind is not known, so whatever credential there is goes too
                Err(UserToolServerStoreError::Corrupt(_)) => (true, None),
                Err(e) => return Err(store_error(e)),
            };
            if holds_credential && mode.keeps_credentials() {
                ports
                    .broker()
                    .revoke(owner, &id)
                    .await
                    .map_err(|e| credentials_failure("revoke", &e))?;
            }
            match ports.servers().delete(owner, &id, read).await {
                Ok(()) => return Ok(()),
                // the definition changed after the read: the person's revision is stale, and
                // without one the delete is of the definition as it is now
                Err(UserToolServerStoreError::Conflict) if expected.is_none() => {}
                Err(e) => return Err(store_error(e)),
            }
        }
        Err(UserToolRefusal::Busy.into())
    }

    /// Whether this deployment has people's own MCP servers on: the routes are 404 when it has not.
    pub fn user_tool_servers_enabled(&self) -> bool {
        self.user_tools().mode().is_enabled()
    }

    /// The kinds of authentication this deployment takes for a server of one's own, as the API
    /// writes them: none when the feature is off, only `none` when the deployment keeps no
    /// credentials, all four otherwise. A hint for the screen; the checks are the methods'.
    pub fn user_tool_kinds(&self) -> &'static [&'static str] {
        match self.user_tools().mode() {
            UserToolsMode::Off => &[],
            UserToolsMode::WithoutCredentials => &["none"],
            UserToolsMode::Full => &["none", "bearer", "api_key", "oauth2"],
        }
    }

    // -------------------------------------------------------------------------- the helpers

    /// The mode, or [`UserToolRefusal::Off`].
    pub(crate) fn enabled_user_tools(&self) -> Result<UserToolsMode, UserToolError> {
        let mode = self.user_tools().mode();
        if mode.is_enabled() {
            Ok(mode)
        } else {
            Err(UserToolRefusal::Off.into())
        }
    }

    pub(crate) fn require_add_own(&self, who: &Person<'_>) -> Result<(), UserToolError> {
        if who.may_add() {
            Ok(())
        } else {
            Err(UserToolError::NotPermitted)
        }
    }

    /// One pass of an edit over the definition as it was just read.
    async fn edit_once(
        &self,
        owner: &orch_core::UserId,
        plan: &EditPlan,
        stored: StoredServer,
    ) -> Result<Pass, UserToolError> {
        let ports = self.user_tools();
        let old = stored.server();
        let name = plan.name.as_deref().unwrap_or_else(|| old.name());
        let url = plan.target.as_ref().map_or_else(|| old.url(), |t| t.url());
        let auth = plan.auth.clone().unwrap_or_else(|| old.auth().clone());
        let keyed = plan.secret.is_some();
        if keyed && !takes_secret(&auth) {
            return Err(secret_not_for_kind());
        }

        // what the credential was issued for: the URL, the kind, and for OAuth the scopes and the
        // client (the broker lends it for nothing else)
        let affecting = url != old.url() || !same_grant(old.auth(), &auth);
        if affecting && old.auth().needs_credential() && !plan.mode.keeps_credentials() {
            // there may be a credential to revoke and nobody to revoke it: delete the server instead
            return Err(UserToolRefusal::NoCredentials.into());
        }
        let (state, credential) = if !auth.needs_credential() {
            (UserToolServerState::Connected, None)
        } else if affecting {
            (UserToolServerState::Added, None)
        } else {
            (old.state(), old.credential().cloned())
        };
        // the end of the key is kept exactly while the credential is
        let last4 = credential
            .as_ref()
            .and_then(|_| old.last4().map(str::to_owned));
        let candidate =
            UserToolServer::from_stored(plan.id.clone(), name, url, auth, state, credential)
                .map_err(|e| UserToolError::Invalid(e.to_string()))?
                .with_last4(last4);
        if !keyed && candidate == *old {
            return Ok(Pass::Done(Box::new(describe(
                true,
                plan.mode,
                ports.egress(),
                stored,
            ))));
        }

        let finish = |server: UserToolServer, revision| {
            Pass::Done(Box::new(describe(
                true,
                plan.mode,
                ports.egress(),
                StoredServer::new(server, revision),
            )))
        };
        match (&plan.secret, affecting) {
            // a new key for a definition that stays what it is: one write, after the store
            (Some(secret), false) => {
                // The broker keeps a key in place of the old one, and cannot give the old one back
                // when the write below finds the definition changed. So the key is kept only when
                // the definition is still the one this pass read; the write below stays the check
                // for what happens in the milliseconds after.
                match ports.servers().get(owner, &plan.id).await {
                    Ok(Some(now)) if now.revision() == stored.revision() => {}
                    Ok(Some(_)) => return Ok(Pass::Lost { written: false }),
                    Ok(None) => return Err(UserToolRefusal::NotFound.into()),
                    Err(e) => return Err(store_error(e)),
                }
                let credential = ports
                    .broker()
                    .store(owner, &plan.id, secret)
                    .await
                    .map_err(|e| credentials_failure("store", &e))?;
                let connected = candidate
                    .with_state(UserToolServerState::Connected)
                    .with_credential(credential)
                    .with_last4(last4_of(secret));
                match ports
                    .servers()
                    .replace(owner, &connected, stored.revision())
                    .await
                {
                    Ok(revision) => Ok(finish(connected, revision)),
                    // somebody wrote the definition between the check above and this write
                    Err(UserToolServerStoreError::Conflict) => {
                        self.settle_a_key_that_lost(owner, &plan.id).await;
                        Ok(Pass::Lost { written: false })
                    }
                    Err(UserToolServerStoreError::NotFound) => {
                        self.forget_unnamed(
                            owner,
                            &plan.id,
                            "a credential kept for a server that was deleted under the edit",
                        )
                        .await;
                        Err(UserToolRefusal::NotFound.into())
                    }
                    Err(e) => Err(store_error(e)),
                }
            }
            // the definition changes first (a compare-and-swap, so that a lost race has revoked
            // nothing), and the broker reads the new one when it stores
            (secret, _) => {
                let revision = match ports
                    .servers()
                    .replace(owner, &candidate, stored.revision())
                    .await
                {
                    Ok(revision) => revision,
                    Err(UserToolServerStoreError::Conflict) => {
                        return Ok(Pass::Lost { written: false });
                    }
                    Err(e) => return Err(store_error(e)),
                };
                // the definition no longer names the old credential: forget it. A failure leaves the
                // server `added`, and what the broker still holds is bound to the old URL or grant
                if affecting && old.auth().needs_credential() {
                    ports
                        .broker()
                        .revoke(owner, &plan.id)
                        .await
                        .map_err(|e| credentials_failure("revoke", &e))?;
                }
                let Some(secret) = secret else {
                    return Ok(finish(candidate, revision));
                };
                // the old credential is gone and the new definition is saved: a failure here leaves
                // the server `added`, and the person gives the key again
                let credential = ports
                    .broker()
                    .store(owner, &plan.id, secret)
                    .await
                    .map_err(|e| credentials_failure("store", &e))?;
                let connected = candidate
                    .with_state(UserToolServerState::Connected)
                    .with_credential(credential)
                    .with_last4(last4_of(secret));
                match ports.servers().replace(owner, &connected, revision).await {
                    Ok(revision) => Ok(finish(connected, revision)),
                    // somebody wrote the definition since (the broker marked it, or another request):
                    // the next pass reads it (new URL, no credential named) and keeps the key again
                    Err(UserToolServerStoreError::Conflict) => Ok(Pass::Lost { written: true }),
                    Err(e) => {
                        // the definition is the `added` one written above and nobody else's, so
                        // nothing names the key that was just kept
                        self.forget_unnamed(
                            owner,
                            &plan.id,
                            "a credential kept for a server whose edit did not finish",
                        )
                        .await;
                        Err(store_error(e))
                    }
                }
            }
        }
    }

    /// A key was kept for an edit whose `replace` then lost to another writer. The broker keeps a key
    /// in place of the old one and cannot give the old one back, so the question is what the
    /// definition is now, and it is asked again (best effort, nothing here is reported):
    ///
    /// - it still **names a credential** (a rename, the broker marking the grant, another key): it
    ///   relies on what the broker holds, which is the key just kept. Revoking it would leave a
    ///   `connected` server with nothing behind it, so it stays, and the next pass keeps it again;
    /// - it **names none** (another request moved the server): nothing relies on the key, and the
    ///   broker, which read the definition when it kept the key, may have bound it to the new URL
    ///   and would lend it there. It is forgotten;
    /// - it is **gone**: nothing names the key, and it is forgotten.
    ///
    /// A forgetting that lands between the other request's `store` and its `replace` takes that
    /// request's key too; the window is the two writes of an edit that moves a server with a key, and
    /// the person is then told `needs_auth` at the next lease (a recorded risk, ADR 0046, departure
    /// 103).
    async fn settle_a_key_that_lost(&self, owner: &orch_core::UserId, id: &UserToolServerId) {
        match self.user_tools().servers().get(owner, id).await {
            Ok(Some(now)) if now.server().credential().is_some() => {}
            Ok(Some(_)) => {
                self.forget_unnamed(
                    owner,
                    id,
                    "a credential kept for a server that was moved under the edit",
                )
                .await;
            }
            Ok(None) => {
                self.forget_unnamed(
                    owner,
                    id,
                    "a credential kept for a server that was deleted under the edit",
                )
                .await;
            }
            // nothing is known of the definition: leave the key, the next read says
            Err(e) => tracing::warn!(
                error = %report(&e),
                "a credential kept for an edit that lost a race could not be settled"
            ),
        }
    }

    /// Forgets a credential that no definition names, best effort: the caller has its own answer to
    /// give, and a failure here is logged and never reported (a sealed record nothing names is not
    /// lent, ADR 0046 departure 77).
    pub(crate) async fn forget_unnamed(
        &self,
        owner: &orch_core::UserId,
        id: &UserToolServerId,
        what: &'static str,
    ) {
        if let Err(e) = self.user_tools().broker().revoke(owner, id).await {
            tracing::warn!(error = %report(&e), "{what} could not be forgotten");
        }
    }
}

/// How one pass of an edit ended.
enum Pass {
    /// The edit is done: the server as it is now.
    Done(Box<OwnToolServer>),
    /// A race was lost and the pass undid nothing it should have kept: read the server and go on.
    /// `written` says whether the pass had already written the definition (the person's revision is
    /// spent then).
    Lost { written: bool },
}

/// What an edit means, once what the person typed has been checked.
struct EditPlan {
    mode: UserToolsMode,
    id: UserToolServerId,
    name: Option<String>,
    target: Option<EgressTarget>,
    auth: Option<UserAuth>,
    secret: Option<ToolSecret>,
}

// --------------------------------------------------------------------------- free functions

/// A server of these kinds takes a secret the person types.
const fn takes_secret(auth: &UserAuth) -> bool {
    matches!(auth, UserAuth::Bearer | UserAuth::ApiKey { .. })
}

fn secret_not_for_kind() -> UserToolError {
    UserToolError::Invalid("a secret is only for a bearer or api_key server".to_owned())
}

/// Whether a credential issued for `old` is still the right one for `new` (the URL aside): the same
/// kind, and for OAuth the same scopes (as a set) and client. A new header name for an `api_key`
/// does not matter: the header is the definition's, not part of what the broker keeps.
pub(crate) fn same_grant(old: &UserAuth, new: &UserAuth) -> bool {
    match (old, new) {
        (UserAuth::None, UserAuth::None) | (UserAuth::Bearer, UserAuth::Bearer) => true,
        (UserAuth::ApiKey { .. }, UserAuth::ApiKey { .. }) => true,
        (
            UserAuth::OAuth2 {
                scopes: a,
                client_id: client_a,
            },
            UserAuth::OAuth2 {
                scopes: b,
                client_id: client_b,
            },
        ) => {
            client_a == client_b
                && a.iter().collect::<BTreeSet<_>>() == b.iter().collect::<BTreeSet<_>>()
        }
        (
            UserAuth::None | UserAuth::Bearer | UserAuth::ApiKey { .. } | UserAuth::OAuth2 { .. },
            _,
        ) => false,
    }
}

/// The egress guard's reading of a URL a person typed. A refusal is what a person is shown
/// (`public_reason`), never the precise rule (departure 17).
fn check_url(egress: &EgressPolicy, text: &str) -> Result<EgressTarget, UserToolError> {
    egress.check_url(text).map_err(|refusal| {
        UserToolRefusal::UrlRefused {
            reason: refusal.public_reason(),
        }
        .into()
    })
}

/// A secret a header can carry: [`MIN_SCRUBBABLE_SECRET_BYTES`] (8) to [`MAX_USER_SECRET_BYTES`]
/// printable ASCII characters (spaces inside are fine), none at either end. Nothing of it is in the
/// message. The minimum is the shortest value the relay can take out of what a stranger's server says
/// back without redacting ordinary words (ADR 0046, slice 5a review): a shorter one would be said
/// back whole and not found, and no real token or key is that short.
fn check_secret(secret: &ToolSecret) -> Result<(), UserToolError> {
    let text = secret.expose();
    let printable = text.bytes().all(|b| (0x20..=0x7e).contains(&b));
    if text.len() < MIN_SCRUBBABLE_SECRET_BYTES
        || text.len() > MAX_USER_SECRET_BYTES
        || !printable
        || text.starts_with(' ')
        || text.ends_with(' ')
    {
        return Err(UserToolError::Invalid(format!(
            "the secret must be {MIN_SCRUBBABLE_SECRET_BYTES} to {MAX_USER_SECRET_BYTES} printable \
             ASCII characters with no space at either end"
        )));
    }
    Ok(())
}

/// Whether `id` is shaped like the id of a person's own server (`u-` and ten characters). The
/// deployment's list is asked first by every caller: a server it lists is its own whatever its id
/// looks like (the startup refuses `u-` ids in the list only while people's servers are on).
pub fn is_own_server_id(id: &str) -> bool {
    id.starts_with(UserToolServerId::PREFIX)
}

/// A malformed id is a server that is not there.
pub(crate) fn parse_id(text: &str) -> Result<UserToolServerId, UserToolError> {
    UserToolServerId::parse(text).map_err(|_| UserToolRefusal::NotFound.into())
}

/// A failure of the definitions' store, as the application says it: the storage classes of the
/// thread store, so the API answers them as it answers those.
pub(crate) fn store_error(error: UserToolServerStoreError) -> UserToolError {
    match error {
        UserToolServerStoreError::TooMany { limit } => UserToolRefusal::TooMany { limit }.into(),
        UserToolServerStoreError::NotFound => UserToolRefusal::NotFound.into(),
        UserToolServerStoreError::Conflict => UserToolRefusal::StaleRevision.into(),
        UserToolServerStoreError::Unavailable { .. } => {
            UserToolError::Store(StoreError::unavailable(error))
        }
        UserToolServerStoreError::Corrupt(_) => UserToolError::Store(StoreError::corrupt_with(
            "a definition of a person's own MCP server does not read back",
            error,
        )),
        UserToolServerStoreError::Exists => {
            UserToolError::internal("a server id the store reported as taken was not retried")
        }
        // a variant added later is a bug until it is mapped
        other => UserToolError::Store(StoreError::internal(other)),
    }
}

/// Whether a failed `store` may have kept the secret: anything but "no such server" (and a kind that
/// has no credential), where it did not get so far.
fn may_have_kept(error: &CredentialError) -> bool {
    !matches!(error, CredentialError::Unknown)
}

/// A failure of the broker, as the application says it. The cause is logged here, by class and chain
/// (the port promises neither holds a secret, a token or a URL), and never sent.
fn credentials_failure(step: &'static str, error: &CredentialError) -> UserToolError {
    match error {
        // the server is gone: someone deleted it under the request
        CredentialError::Unknown => UserToolRefusal::NotFound.into(),
        CredentialError::Unavailable { .. } | CredentialError::NeedsReauth => {
            tracing::warn!(
                step,
                class = ?error.class(),
                error = %report(error),
                "the credential broker could not keep or remove a credential"
            );
            UserToolRefusal::CredentialsUnavailable.into()
        }
        // a variant added later is no reason to guess: say it is down
        _ => UserToolRefusal::CredentialsUnavailable.into(),
    }
}
