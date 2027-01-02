//! `App` as the host of people's own MCP servers: the logic is in `orch-user-tools`, and this file
//! gives it the ports, the clock, the id source, the callback address and the authorization locks,
//! decides who holds `tools.user.add`, and maps its errors to `AppError` with the class unchanged.
//! The routes call the methods here and nothing else.

use futures::StreamExt;
use futures::stream::BoxStream;
use orch_core::{Timestamp, UserId};
use orch_ports::{Clock, IdGen, Ports, RedirectUri, ServerRevision, Topic, Wakeup};
use orch_user_tools::{
    AddUserToolServer, AuthorizationOutcome, AuthorizeLocks, EditUserToolServer, OAuthCallback,
    OwnServers, OwnToolServer, Person, StartedAuthorization, UserToolError, UserToolHost,
    UserToolRefusal, UserToolService,
};

use crate::{App, AppError, Permission, Requester, Resource};

impl From<UserToolRefusal> for AppError {
    fn from(refusal: UserToolRefusal) -> Self {
        AppError::UserTool(refusal)
    }
}

impl From<UserToolError> for AppError {
    fn from(error: UserToolError) -> Self {
        match error {
            UserToolError::Refused(refusal) => refusal.into(),
            UserToolError::NotPermitted => AppError::missing_permission(Permission::ToolsUserAdd),
            UserToolError::Invalid(detail) => AppError::Invalid(detail),
            UserToolError::Unprocessable(detail) => AppError::Unprocessable(detail),
            UserToolError::Store(error) => AppError::Store(error),
            UserToolError::Internal(detail) => AppError::internal(detail),
        }
    }
}

impl<P: Ports> UserToolHost for App<P> {
    type Tools = P::UserTools;

    fn user_tools(&self) -> &P::UserTools {
        App::user_tools(self)
    }

    fn now(&self) -> Timestamp {
        self.ports().clock().now()
    }

    fn new_token_bytes(&self) -> [u8; 16] {
        self.ports().ids().new_token_bytes()
    }

    fn oauth_redirect(&self) -> Option<&RedirectUri> {
        self.user_tool_redirect()
    }

    fn authorize_locks(&self) -> &AuthorizeLocks {
        &self.authorize_locks
    }
}

impl<P: Ports> App<P> {
    /// Who asks, for the logic: the person and whether they hold `tools.user.add`.
    fn person<'a>(&self, who: &'a impl Requester) -> Person<'a> {
        Person::new(who.user(), self.may_add_own(who))
    }

    /// The person's own servers, with what each is to them now (ADR 0046, decisions 2 and 4). It
    /// needs no permission; the route adds its own (`thread.write` for the picker).
    ///
    /// # Errors
    /// [`AppError::Store`] when the definitions cannot be read now.
    pub async fn list_own_tool_servers(
        &self,
        who: &impl Requester,
    ) -> Result<OwnServers, AppError> {
        Ok(UserToolService::new(self)
            .list_own_tool_servers(&self.person(who))
            .await?)
    }

    /// Whether the server `id` may be attached to a thread of `owner`, whose request is `who`.
    /// See `UserToolService::check_own_attach`.
    pub(crate) async fn check_own_attach(
        &self,
        who: &impl Requester,
        owner: &UserId,
        id: &str,
    ) -> Result<(), AppError> {
        Ok(UserToolService::new(self)
            .check_own_attach(&self.person(who), owner, id)
            .await?)
    }

    /// Whether `who` may use their own server `id` now, as to look at its tools.
    ///
    /// # Errors
    /// [`UserToolRefusal::NotFound`] for an id that is not the person's and while the feature is off;
    /// [`UserToolRefusal::NotReady`] with the reason; [`AppError::Store`].
    pub async fn check_own_server(&self, who: &impl Requester, id: &str) -> Result<(), AppError> {
        let owner = who.user();
        if !self.owns_user_tool_server(owner, id).await? {
            return Err(UserToolRefusal::NotFound.into());
        }
        self.check_own_attach(who, owner, id).await
    }

    /// The ids of the person's own servers that are ready, for an agent that runs on a computer of theirs.
    ///
    /// # Errors
    /// [`UserToolRefusal::Off`] while the feature is off; [`AppError::Forbidden`] without `tools.user.add` and for an API
    /// key, which nobody's servers are lent to; [`AppError::Store`].
    pub async fn own_servers_ready(
        &self,
        who: &impl Requester,
    ) -> Result<std::collections::BTreeSet<String>, AppError> {
        let access = self.access(who);
        if access.is_api_key() || !self.may_add_own(who) {
            return Err(AppError::missing_permission(Permission::ToolsUserAdd));
        }
        match self.list_own_tool_servers(who).await? {
            OwnServers::Listed(servers) => Ok(servers
                .iter()
                .filter(|server| server.reason().is_none())
                .map(|server| server.id().as_str().to_owned())
                .collect()),
            _ => Err(UserToolRefusal::Off.into()),
        }
    }

    /// `prepareUserTools`: `who` is writing a message, so every process that relays their own servers reads now what those
    /// offer. It waits for none of them, and says nothing when there is none.
    ///
    /// # Errors
    /// As [`own_servers_ready`](Self::own_servers_ready), and [`AppError::Block`] for a blocked person.
    pub async fn prepare_own_tools(&self, who: &impl Requester) -> Result<(), AppError> {
        self.check_block_of(&self.access(who)).await?;
        if !self.own_servers_ready(who).await?.is_empty() {
            self.notify(Topic::OwnTools(who.user().clone())).await;
        }
        Ok(())
    }

    /// The people who are writing, from now on ([`prepare_own_tools`](Self::prepare_own_tools)), told to every process.
    pub fn own_tools_wanted(&self) -> BoxStream<'static, UserId> {
        let person = |topic| match topic {
            Topic::OwnTools(person) => Some(person),
            _ => None,
        };
        self.ports()
            .wakeup()
            .subscribe()
            .filter_map(move |topic| std::future::ready(person(topic)))
            .boxed()
    }

    /// Whether `owner` has a server of the id `id` (a fork carries the servers its new owner owns).
    ///
    /// # Errors
    /// [`AppError::Store`] when the definitions cannot be read now.
    pub(crate) async fn owns_user_tool_server(
        &self,
        owner: &UserId,
        id: &str,
    ) -> Result<bool, AppError> {
        Ok(UserToolService::new(self)
            .owns_user_tool_server(owner, id)
            .await?)
    }

    /// Adds a server of the person's own (`POST /api/user-tool-servers`). Needs `tools.user.add`.
    /// The order of writes around the broker is in the docs of `orch-user-tools`.
    ///
    /// # Errors
    /// [`UserToolRefusal::Off`]; [`AppError::Forbidden`] without the permission;
    /// [`AppError::Invalid`] for a name, header, scope, client id or secret that cannot be used;
    /// [`UserToolRefusal::UrlRefused`]; [`UserToolRefusal::NoCredentials`];
    /// [`UserToolRefusal::CredentialsUnavailable`];
    /// [`UserToolRefusal::Busy`]; [`AppError::Store`].
    pub async fn add_user_tool_server(
        &self,
        who: &impl Requester,
        request: AddUserToolServer,
    ) -> Result<OwnToolServer, AppError> {
        Ok(UserToolService::new(self)
            .add_user_tool_server(&self.person(who), request)
            .await?)
    }

    /// Changes a server of the person's own (`PATCH /api/user-tool-servers/{id}`). Needs
    /// `tools.user.add`.
    ///
    /// # Errors
    /// As [`add_user_tool_server`](Self::add_user_tool_server), and [`UserToolRefusal::NotFound`] for
    /// an id that is not the person's, [`UserToolRefusal::StaleRevision`], and
    /// [`AppError::Invalid`] for an edit that changes nothing.
    pub async fn edit_user_tool_server(
        &self,
        who: &impl Requester,
        id: &str,
        edit: EditUserToolServer,
    ) -> Result<OwnToolServer, AppError> {
        Ok(UserToolService::new(self)
            .edit_user_tool_server(&self.person(who), id, edit)
            .await?)
    }

    /// Deletes a server of the person's own (`DELETE /api/user-tool-servers/{id}`). Needs **no**
    /// permission: a person whose `tools.user.add` was taken away can still remove what they added.
    ///
    /// # Errors
    /// [`UserToolRefusal::Off`], [`UserToolRefusal::NotFound`] (also the second time),
    /// [`UserToolRefusal::StaleRevision`] when `expected` is given and the server has changed,
    /// [`UserToolRefusal::CredentialsUnavailable`], [`AppError::Store`].
    pub async fn delete_user_tool_server(
        &self,
        who: &impl Requester,
        id: &str,
        expected: Option<ServerRevision>,
    ) -> Result<(), AppError> {
        Ok(UserToolService::new(self)
            .delete_user_tool_server(&self.person(who), id, expected)
            .await?)
    }

    /// Whether this deployment has people's own MCP servers on: the routes are 404 when it has not.
    pub fn user_tool_servers_enabled(&self) -> bool {
        UserToolService::new(self).user_tool_servers_enabled()
    }

    /// The kinds of authentication this deployment takes for a server of one's own, as the API
    /// writes them. A hint for the screen; the checks are the methods'.
    pub fn user_tool_kinds(&self) -> &'static [&'static str] {
        UserToolService::new(self).user_tool_kinds()
    }

    /// Whether the person holds `tools.user.add`.
    pub(crate) fn may_add_own(&self, who: &impl Requester) -> bool {
        self.access(who)
            .check(Permission::ToolsUserAdd, &Resource::Anything)
            .is_ok()
    }

    /// Starts the OAuth authorization of a server of the person's own
    /// (`POST /api/user-tool-servers/{id}/authorize`). Needs `tools.user.add`.
    ///
    /// # Errors
    /// [`UserToolRefusal::Off`]; [`AppError::Forbidden`] without the permission;
    /// [`UserToolRefusal::NoCredentials`]; [`UserToolRefusal::OAuthNotConfigured`];
    /// [`UserToolRefusal::NotFound`]; [`UserToolRefusal::EgressRefused`];
    /// [`UserToolRefusal::AuthorizationUnavailable`]; [`AppError::Store`].
    pub async fn authorize_user_tool_server(
        &self,
        who: &impl Requester,
        id: &str,
    ) -> Result<StartedAuthorization, AppError> {
        Ok(UserToolService::new(self)
            .authorize_user_tool_server(&self.person(who), id)
            .await?)
    }

    /// Finishes an authorization with what the browser brought back to the callback
    /// (`GET /api/user-tool-servers/oauth/callback`). **No person is asked for.**
    pub async fn finish_user_tool_authorization(
        &self,
        callback: OAuthCallback,
    ) -> AuthorizationOutcome {
        UserToolService::new(self)
            .finish_user_tool_authorization(callback)
            .await
    }
}
