//! Roles, permissions and the one question the application asks of them: may this person do this
//! to that (ADR 0033).
//!
//! The model is pure: no I/O, no clock, no ports. A [`Policy`] maps role names, as an identity
//! provider spells them (a group, a realm role), to a [`RoleGrant`]: the [`Permission`]s the role
//! holds and the agents they are about. A person's [`Access`] is the union of the grants of the roles they carry, and
//! [`Policy::allows`] / [`Policy::check`] answer for one [`Resource`].
//!
//! **Fail closed.** A role the policy does not name grants nothing. A person none of whose roles
//! is named gets the policy's *default role* (`auth.defaultRole`), and nothing at all when there is
//! none. A permission over a resource of another kind (`thread.read` asked of an agent) is
//! denied.
//!
//! **Own, and nothing else.** A permission over threads reaches the threads the person owns (the
//! owner is the e-mail, [`Principal::user`]) and no others: **no role, `admin` included, reads or
//! acts on another person's thread** (ADR 0039, which reverses owner decision 4 of ADR 0033). There
//! is no wider [`Scope`] to grant, so a configuration cannot grant one by accident. `admin` is an
//! operational permission that gives no access to what people wrote.
//!
//! **An agent a registry lists has a second condition, its audience** (ADR 0045, decision 1). To
//! read it (`agent.read`) or invoke it (`agent.invoke`) a person needs **both** that a role of
//! theirs grants the permission over the agent's id (`auth.roles`, as always), **and** that the
//! agent's [`AgentAudience`] lets them in: it holds `"*"`, or one of the values of their roles
//! claim, or a role of theirs holds `admin`. An agent with no audience is for administrators only
//! (fail closed). The deployment's own agents have no audience and keep the first condition alone.
//! Both conditions are asked in one place, [`Access::allows`] over a [`Resource::Agent`] that
//! carries the agent's audience, so a check cannot be made without it.
//!
//! **Reading through a link is a second check, not a scope** (ADR 0040). A [`Resource::SharedThread`]
//! is a thread somebody else shared: `thread.read` (and `artifact.read` for its files) is granted
//! over it, at any role, when the thread is *effectively* shared with signed-in people or wider,
//! and nothing else is: no `thread.write`, no `thread.share`, no `admin`. A public thread is read
//! by anybody and asks no one's roles, so it never comes here.
//!
//! Two answers, because they are told apart on the wire: a person whose roles do not hold a
//! permission at all is [`Denied::Permission`] (403: the answer does not depend on what is asked
//! for, so it leaks nothing), and one who holds it but not over this resource is
//! [`Denied::OutOfScope`] (a thread that is not the person's is then 404, so its existence never
//! leaks).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use orch_core::{AccessTier, AgentId, CloudAgentId, ModelId, NetworkTier, UserId, Visibility};
use orch_ports::{AgentAudience, AgentOwner, Principal, Role};

/// What a role may be granted. The names follow the platform's vocabulary
/// (`another-agentic-platform` `docs/architecture/08-security.md`, section 52).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// `agent.read`: see an agent in the list and read its card.
    AgentRead,
    /// `agent.invoke`: start a thread on an agent, or send it a message.
    AgentInvoke,
    /// `thread.read`: read threads: the thread, its log and stream, its export, its branches.
    ThreadRead,
    /// `thread.write`: act on threads: start one, send, answer, cancel, rename, describe, fork.
    ThreadWrite,
    /// `thread.share`: set, widen, narrow or rotate the visibility of one's own thread (ADR 0040).
    /// It takes no scope (the only thread a person can act on is their own). Taking a link down is
    /// not gated by it: the owner can always revoke.
    ThreadShare,
    /// `thread.delete`: delete one's own thread, which erases it with its edits and its files (ADR
    /// 0043). It takes no scope (the only thread a person can erase is their own), and **it does not
    /// need `thread.write`**: a person who may only read may still erase their own data. A
    /// deployment can withhold it (a legal hold, for instance); the people in such a role are erased
    /// by the operator.
    ThreadDelete,
    /// `artifact.read`: download the files of the threads the person may read.
    ArtifactRead,
    /// `admin`: operational and content-free (ADR 0039). It reaches no thread, no file and no
    /// listing of other people's; it names what a future endpoint may show an operator, which is
    /// never a person's content.
    Admin,
    /// `tools.user.add`: add, edit, authorize and re-key an MCP server of one's own (ADR 0046). It
    /// takes no scope (a person's servers are the person's own), and **it is granted to no role by
    /// default: `admin` does not imply it**, the built-in `user` and `admin` do not hold it, and a
    /// deployment lists it for the roles it chooses. Listing, attaching and removing one's own
    /// servers are not gated by it, so a person whose permission is taken away can still remove what
    /// they added.
    ToolsUserAdd,
    /// `prompts.share`: share a prompt of one's own with roles (ADR 0070): any write whose result
    /// is shared. It takes no scope (a person's prompts are the person's own), and **it is granted
    /// to no role by default: `admin` does not imply it**, and a deployment lists it for the roles
    /// it chooses. Saving, reading, rendering, unsharing and deleting one's own prompts are not
    /// gated by it, so a person whose permission is taken away can still withdraw what they shared.
    PromptsShare,
    /// `account.link`: start and complete the link of one's own external account, today GitHub (ADR
    /// 0064). It takes no scope (a link is the person's own), and **it is granted to no built-in role:
    /// `admin` does not imply it**; a deployment lists it for the roles it chooses (the chart's `user`
    /// role gets it once `links.github` is on). Reading one's link and unlinking are not gated by it,
    /// so a person whose permission is taken away can still remove what they linked.
    AccountLink,
    /// `account.delete`: erase one's own account (ADR 0098): every thread, file, server of one's own,
    /// prompt and link of the person, keeping only counts for a set time. It takes no scope, and **it is
    /// granted to no role by default: `admin` does not imply it**; a deployment lists it for the roles it
    /// chooses. It lets a person erase their own account and never another's: anybody else's is a 404.
    AccountDelete,
    /// `apikey.create`: make an API key of one's own (ADR 0083, `ApiKeyCreate`). It takes no scope (a key is
    /// the person's own), and **it is granted to no role by default: `admin` does not imply it**; a
    /// deployment lists it for the roles it chooses. A key holds only permissions its maker holds when it
    /// is made, and never this one. Listing and revoking one's own keys are not gated by it, so a person
    /// whose permission is taken away can still revoke what they made.
    ApiKeyCreate,
    /// `person.block`: use the kill switch (issue #295): block a person, lift a block and list the blocks. It
    /// takes no scope, and **it is granted to no built-in role**; a deployment lists it for the roles it chooses.
    /// It gives nothing else of what `admin` gives, and `admin` may use the switch without it. A person who
    /// holds it can be blocked, which only `admin` prevents.
    PersonBlock,
}

impl Permission {
    /// Every permission, in the order they are listed.
    pub const ALL: [Permission; 14] = [
        Permission::AgentRead,
        Permission::AgentInvoke,
        Permission::ThreadRead,
        Permission::ThreadWrite,
        Permission::ThreadShare,
        Permission::ThreadDelete,
        Permission::ArtifactRead,
        Permission::Admin,
        Permission::ToolsUserAdd,
        Permission::PromptsShare,
        Permission::AccountLink,
        Permission::AccountDelete,
        Permission::ApiKeyCreate,
        Permission::PersonBlock,
    ];

    /// The name used in the configuration and by `GET /api/me`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Permission::AgentRead => "agent.read",
            Permission::AgentInvoke => "agent.invoke",
            Permission::ThreadRead => "thread.read",
            Permission::ThreadWrite => "thread.write",
            Permission::ThreadShare => "thread.share",
            Permission::ThreadDelete => "thread.delete",
            Permission::ArtifactRead => "artifact.read",
            Permission::Admin => "admin",
            Permission::ToolsUserAdd => "tools.user.add",
            Permission::PromptsShare => "prompts.share",
            Permission::AccountLink => "account.link",
            Permission::AccountDelete => "account.delete",
            Permission::ApiKeyCreate => "apikey.create",
            Permission::PersonBlock => "person.block",
        }
    }

    /// The permission named `name`, exactly.
    pub fn parse(name: &str) -> Option<Permission> {
        Permission::ALL.into_iter().find(|p| p.as_str() == name)
    }

    /// Whether no API key may hold the permission (ADR 0083): a key does not make keys (`apikey.create`), does
    /// not erase an account (`account.delete`) and does not add a tool server of its maker's (`tools.user.add`).
    /// The application refuses these scopes when a key is made, and the policy cuts them from a key that holds
    /// them all the same.
    pub const fn barred_for_a_key(self) -> bool {
        matches!(
            self,
            Permission::ApiKeyCreate | Permission::AccountDelete | Permission::ToolsUserAdd
        )
    }

    /// Whether the permission is over threads and so has a scope.
    pub const fn is_scoped(self) -> bool {
        matches!(
            self,
            Permission::ThreadRead | Permission::ThreadWrite | Permission::ArtifactRead
        )
    }

    /// Whether the permission is over agents and so is limited by a role's `agents`.
    pub const fn is_over_agents(self) -> bool {
        matches!(self, Permission::AgentRead | Permission::AgentInvoke)
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How far a permission over threads reaches: the threads the person owns, and no others (ADR
/// 0039). The type has one value on purpose: a wider reach is not a thing this application can be
/// told to grant, and `GET /api/me` still says `own` for a client that reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// The threads the person owns.
    Own,
}

impl Scope {
    /// The name used in the configuration and by `GET /api/me`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Scope::Own => "own",
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which agents a role's agent permissions are about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentScope {
    /// Every agent (`"*"`).
    All,
    /// These agents, by id, and no other.
    Only(BTreeSet<AgentId>),
}

impl AgentScope {
    /// The scope the agent ids and `"*"` of a configuration say: `"*"` anywhere in the list is
    /// every agent, an empty list is no agent.
    pub fn from_patterns<I, S>(patterns: I) -> AgentScope
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut only = BTreeSet::new();
        for pattern in patterns {
            let pattern = pattern.as_ref().trim();
            if pattern == "*" {
                return AgentScope::All;
            }
            if !pattern.is_empty() {
                only.insert(AgentId::new(pattern));
            }
        }
        AgentScope::Only(only)
    }

    /// Whether the scope covers `agent`.
    pub fn admits(&self, agent: &AgentId) -> bool {
        match self {
            AgentScope::All => true,
            AgentScope::Only(ids) => ids.contains(agent),
        }
    }

    /// The scope with every agent id it names replaced by `canonical(id)`: a role that names an
    /// agent by an alias (ADR 0049) is about the agent the alias names.
    #[must_use]
    pub fn canonicalized(self, canonical: impl Fn(&AgentId) -> AgentId) -> AgentScope {
        match self {
            AgentScope::All => AgentScope::All,
            AgentScope::Only(ids) => AgentScope::Only(ids.iter().map(canonical).collect()),
        }
    }

    /// The scope that covers what either covers.
    #[must_use]
    pub fn union(self, other: AgentScope) -> AgentScope {
        match (self, other) {
            (AgentScope::All, _) | (_, AgentScope::All) => AgentScope::All,
            (AgentScope::Only(mut a), AgentScope::Only(b)) => {
                a.extend(b);
                AgentScope::Only(a)
            }
        }
    }

    /// The patterns of the scope as a configuration writes them: `["*"]`, or the ids in order.
    pub fn patterns(&self) -> Vec<String> {
        match self {
            AgentScope::All => vec!["*".to_owned()],
            AgentScope::Only(ids) => ids.iter().map(ToString::to_string).collect(),
        }
    }
}

/// What one role grants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleGrant {
    /// The permissions the role holds.
    pub permissions: BTreeSet<Permission>,
    /// The highest access tier the role may pick for a message (`auth.roles.<role>.maxTier`, ADR
    /// 0061): a ceiling, not a permission. `None`: no cap.
    pub max_tier: Option<AccessTier>,
    /// The highest network tier the role may pick for a message (`auth.roles.<role>.maxNetworkTier`,
    /// ADR 0062): a ceiling, not a permission. `None`: no cap.
    pub max_network_tier: Option<NetworkTier>,
    /// The models of the model relay the role may use or pick (`auth.roles.<role>.models`, ADR
    /// 0063): a ceiling, not a permission. `None`: every model of the relay. Models an agent has of
    /// its own are not in it.
    pub models: Option<BTreeSet<ModelId>>,
    /// The agents `agent.read` and `agent.invoke` are about.
    pub agents: AgentScope,
}

impl RoleGrant {
    /// A role that grants nothing.
    pub fn none() -> RoleGrant {
        RoleGrant {
            permissions: BTreeSet::new(),
            max_tier: None,
            max_network_tier: None,
            agents: AgentScope::Only(BTreeSet::new()),
            models: None,
        }
    }

    /// The role of an ordinary person: everything except `admin`, over their own threads and
    /// every agent.
    pub fn user() -> RoleGrant {
        RoleGrant {
            permissions: BTreeSet::from([
                Permission::AgentRead,
                Permission::AgentInvoke,
                Permission::ThreadRead,
                Permission::ThreadWrite,
                Permission::ThreadShare,
                Permission::ThreadDelete,
                Permission::ArtifactRead,
            ]),
            max_tier: None,
            max_network_tier: None,
            agents: AgentScope::All,
            models: None,
        }
    }

    /// The administrator: a user who also holds `admin`. Operational and content-free (ADR 0039):
    /// the administrator reads and acts on their own threads, as a user does, and on nobody's else.
    pub fn admin() -> RoleGrant {
        let mut grant = RoleGrant::user();
        grant.permissions.insert(Permission::Admin);
        grant
    }

    fn holds(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }
}

/// Why a [`Policy`] cannot be built.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum PolicyError {
    /// The default role names a role the policy does not define: a person would get nothing, and
    /// the operator would not know why.
    #[error("the default role {0:?} is not one of the roles")]
    UnknownDefaultRole(String),
}

/// Which roles grant what (`auth.roles`), and the role of a person none of whose roles is known
/// (`auth.defaultRole`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    roles: BTreeMap<Role, RoleGrant>,
    default_role: Option<Role>,
}

/// The roles of a deployment that defines none (`auth.roles` absent): `user` and `admin`, as ADR
/// 0033 gives them.
pub fn built_in_roles() -> BTreeMap<Role, RoleGrant> {
    BTreeMap::from([
        (Role::new("user"), RoleGrant::user()),
        (Role::new("admin"), RoleGrant::admin()),
    ])
}

impl Default for Policy {
    /// The policy of a deployment that configures none: `user` and `admin` as the ADR gives them,
    /// and everyone who has no known role is a `user`. In the proxy-header mode nobody has a role,
    /// so this is what keeps that mode as it was: everyone is a user.
    fn default() -> Self {
        Policy {
            roles: built_in_roles(),
            default_role: Some(Role::new("user")),
        }
    }
}

impl Policy {
    /// A policy of `roles`, with `default_role` for a person none of whose roles is among them.
    ///
    /// # Errors
    /// [`PolicyError::UnknownDefaultRole`] when `default_role` is not one of `roles`.
    pub fn new(
        roles: BTreeMap<Role, RoleGrant>,
        default_role: Option<Role>,
    ) -> Result<Policy, PolicyError> {
        if let Some(role) = &default_role
            && !roles.contains_key(role)
        {
            return Err(PolicyError::UnknownDefaultRole(role.to_string()));
        }
        Ok(Policy {
            roles,
            default_role,
        })
    }

    /// The policy with the agent ids of every role replaced by `canonical(id)`, so that a role
    /// written with an alias of an agent (ADR 0049) grants what it says for the agent. A request
    /// asks about the canonical id (`App::canonical_agent` of `orch-app`).
    #[must_use]
    pub fn with_canonical_agents(mut self, canonical: impl Fn(&AgentId) -> AgentId) -> Policy {
        for grant in self.roles.values_mut() {
            let agents = std::mem::replace(&mut grant.agents, AgentScope::All);
            grant.agents = agents.canonicalized(&canonical);
        }
        self
    }

    /// A policy that grants nothing to anybody.
    pub fn deny_all() -> Policy {
        Policy {
            roles: BTreeMap::new(),
            default_role: None,
        }
    }

    /// The role names the policy defines.
    pub fn role_names(&self) -> impl Iterator<Item = &Role> {
        self.roles.keys()
    }

    /// The default role, if there is one.
    pub fn default_role(&self) -> Option<&Role> {
        self.default_role.as_ref()
    }

    /// Whether somebody could invoke `agent`, whose audience is `audience`: some role of the
    /// policy lets its holders invoke it (`agent.invoke` over an agent scope that names it), and
    /// the audience can let somebody in. For a caller that acts for a person whose roles it does
    /// not have (a role is a claim of a request's credential, never stored): the question that can
    /// be asked is whether anyone could, so an agent no role names is refused for everybody.
    ///
    /// The values of an audience are names the identity provider gives and the policy does not
    /// know, so an audience of `"*"` or of values can let somebody in; one that is for
    /// administrators only ([`AgentAudience::AdminsOnly`]) can only when some role of the policy
    /// holds `admin`. Whom it lets in is [`Access::allows`]'s to say, with the person's roles.
    pub fn any_role_may_invoke(&self, agent: &AgentId, audience: &AgentAudience) -> bool {
        // An owner's agent is not named by a role's `agents`: any role that invokes is enough. Before the registry is
        // read (`Static`, no audience yet) a cloud agent's id is asked the same way, as `check_scope` asks it.
        let owned = matches!(
            audience,
            AgentAudience::Owner(_) | AgentAudience::Shared { .. }
        ) || (matches!(audience, AgentAudience::Static)
            && CloudAgentId::parse(agent.as_str()).is_ok());
        let covered = self.roles.values().any(|grant| {
            grant.holds(Permission::AgentInvoke) && (owned || grant.agents.admits(agent))
        });
        covered
            && match audience {
                AgentAudience::Static
                | AgentAudience::Everyone
                | AgentAudience::Roles(_)
                | AgentAudience::Owner(_)
                | AgentAudience::Shared { .. } => true,
                AgentAudience::AdminsOnly => self
                    .roles
                    .values()
                    .any(|grant| grant.holds(Permission::Admin)),
            }
    }

    /// What `who` may do: the union of the grants of the roles they carry that the policy knows,
    /// or the default role's when none is known. Nobody holds anything under a name the threads of a shared project are
    /// kept under (ADR 0139): an identity provider that gives one out would give out the project's chats with it.
    pub fn access<'p>(&'p self, who: &impl Requester) -> Access<'p> {
        if orch_core::ProjectThreads::is_key(who.user()) {
            return Access {
                user: who.user().clone(),
                claims: Vec::new(),
                roles: Vec::new(),
                cap: Some(BTreeSet::new()),
            };
        }
        let mut roles: Vec<(&'p Role, &'p RoleGrant)> = who
            .roles()
            .into_iter()
            .filter_map(|role| self.roles.get_key_value(role))
            .collect();
        if roles.is_empty()
            && let Some(role) = &self.default_role
            && let Some(entry) = self.roles.get_key_value(role)
        {
            roles.push(entry);
        }
        roles.sort_by(|a, b| a.0.cmp(b.0));
        roles.dedup_by(|a, b| a.0 == b.0);
        // An API key acts as its maker's roles cut to its scopes (ADR 0083): a scope that is no permission
        // counts for nothing, and the permissions no key may hold are never in the cut.
        let cap = who.key_scopes().map(|scopes| {
            scopes
                .iter()
                .filter_map(|name| Permission::parse(name))
                .filter(|permission| !permission.barred_for_a_key())
                .collect::<BTreeSet<Permission>>()
        });
        Access {
            user: who.user().clone(),
            claims: who.roles().into_iter().cloned().collect(),
            roles,
            cap,
        }
    }

    /// Whether `who` may use `permission` on `resource`. A convenience for
    /// [`Access::allows`] when one question is asked.
    pub fn allows(
        &self,
        who: &impl Requester,
        permission: Permission,
        resource: &Resource<'_>,
    ) -> bool {
        self.access(who).allows(permission, resource)
    }

    /// [`Access::check`] for one question.
    ///
    /// # Errors
    /// [`Denied`], telling a permission the person lacks from a resource out of its reach.
    pub fn check(
        &self,
        who: &impl Requester,
        permission: Permission,
        resource: &Resource<'_>,
    ) -> Result<(), Denied> {
        self.access(who).check(permission, resource)
    }
}

/// What a request is from: a user, and the roles the credential carried. A [`Principal`] is one;
/// a bare [`UserId`] is a person whose credential carried no roles (a thread's owner acting in a
/// test, or through the proxy header), and so has the policy's default role.
pub trait Requester {
    /// The person: the key of what they own.
    fn user(&self) -> &UserId;

    /// The roles the credential carried, as an identity provider spelled them.
    fn roles(&self) -> Vec<&Role>;

    /// The client the edge stamped on the request ([`Principal::edge_client`]): `None` for a
    /// requester that is not a request through the edge (a bare [`UserId`], a token, the proxy).
    fn edge_client(&self) -> Option<&orch_core::EdgeClient> {
        None
    }

    /// The identity provider's subject ([`Principal::subject`]): `None` for a requester that has no token
    /// (a bare [`UserId`], the proxy). Told to the operator's sign-up hook and to nothing else.
    fn subject(&self) -> Option<&str> {
        None
    }

    /// The person's e-mail address, as the credential carries it ([`Principal::email`]): `None` for one that
    /// names none (the edge, a bare [`UserId`]). Told to the operator's sign-up hook and to nothing else.
    fn email(&self) -> Option<&str> {
        None
    }

    /// The permissions an API key may use, by name, when the request is made with one ([`Principal::key_scopes`]):
    /// `None` for every other credential. The policy cuts the roles' grants to these.
    fn key_scopes(&self) -> Option<&BTreeSet<String>> {
        None
    }

    /// The id of the API key the request is made with ([`Principal::key_id`]): `None` for every other
    /// requester. A schedule made with a key records it.
    fn key_id(&self) -> Option<orch_ports::ApiKeyId> {
        None
    }
}

impl Requester for Principal {
    fn user(&self) -> &UserId {
        &self.user
    }

    fn roles(&self) -> Vec<&Role> {
        self.roles.iter().collect()
    }

    fn edge_client(&self) -> Option<&orch_core::EdgeClient> {
        self.edge_client.as_ref()
    }

    fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    fn key_scopes(&self) -> Option<&BTreeSet<String>> {
        self.key_scopes.as_ref()
    }

    fn key_id(&self) -> Option<orch_ports::ApiKeyId> {
        self.key_id
    }
}

impl Requester for UserId {
    fn user(&self) -> &UserId {
        self
    }

    fn roles(&self) -> Vec<&Role> {
        Vec::new()
    }
}

/// What a permission is used on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource<'a> {
    /// A thread of `owner`, or what belongs to it (its log, its files).
    Thread {
        /// The thread's owner.
        owner: &'a UserId,
    },
    /// A thread its owner shared, read by somebody else through its link (ADR 0040). `effective`
    /// is what is served now: the thread's visibility capped by the deployment's.
    SharedThread {
        /// `min(visibility, cap)`.
        effective: Visibility,
    },
    /// An agent, with whom it is for (ADR 0045): `agent.read` and `agent.invoke` are asked of an
    /// agent together with its audience, which the registry's entry holds. Asking only the roles'
    /// side of the question, before the registry has been asked, is `Access::check_scope`; `orch-app` uses it
    /// for an agent known by its id alone.
    Agent {
        /// The agent's id.
        id: &'a AgentId,
        /// Whom the agent is for: [`AgentAudience::Static`] for one of the deployment's own, the
        /// entry's audience for one a registry lists.
        audience: &'a AgentAudience,
    },
    /// Nothing in particular: the permission itself (`admin`, or the right to start a thread).
    Anything,
}

/// Why a permission was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    /// The person's roles do not hold the permission at all. What is asked for does not matter,
    /// so the answer says nothing about it.
    Permission(Permission),
    /// The roles hold the permission, not over this resource: another person's thread, or an
    /// agent a role's `agents` do not name.
    OutOfScope(Permission),
    /// The roles hold the permission over the agent, and the agent's audience leaves the person
    /// out (ADR 0045). An agent that is for people the person is not one of must look, to a person
    /// who asks for it by name, like an agent that does not exist: a caller answers this as it
    /// answers an agent the registry does not list, unless the person already has the agent in a
    /// thread of their own.
    Audience(Permission),
}

/// What one person may do: the grants of their known roles. Built by [`Policy::access`].
#[derive(Debug, Clone)]
pub struct Access<'p> {
    user: UserId,
    /// Every role the credential carried, known to the policy or not, as the identity provider
    /// spelled them: what an agent's audience is read against (ADR 0045). Unlike `roles`, which
    /// holds only the roles the policy maps to permissions.
    claims: Vec<Role>,
    roles: Vec<(&'p Role, &'p RoleGrant)>,
    /// What an API key may use: `Some` only for a request made with a key (ADR 0083). Every question the
    /// roles answer is asked through [`Access::holds`], which is `false` for a permission outside this set.
    cap: Option<BTreeSet<Permission>>,
}

impl<'p> Access<'p> {
    /// Whether `grant` holds `permission` **and** the credential may use it: a key is cut to its scopes.
    fn holds(&self, grant: &RoleGrant, permission: Permission) -> bool {
        self.cap
            .as_ref()
            .is_none_or(|cap| cap.contains(&permission))
            && grant.holds(permission)
    }

    /// Whether the credential is an API key (ADR 0083): one the policy cut to its scopes.
    pub fn is_api_key(&self) -> bool {
        self.cap.is_some()
    }

    /// The person's id: the e-mail the identity layer authenticated.
    pub fn user(&self) -> &UserId {
        &self.user
    }

    /// The roles of the person that hold `permission`: what the `limits` section reads to tell an administrator's
    /// roles from the others (issue #282).
    pub fn roles_holding(&self, permission: Permission) -> impl Iterator<Item = &'p Role> + '_ {
        self.roles
            .iter()
            .filter(move |(_, grant)| self.holds(grant, permission))
            .map(|(role, _)| *role)
    }

    /// The roles that count: the known roles the credential carried, or the default role.
    pub fn roles(&self) -> impl Iterator<Item = &'p Role> + '_ {
        self.roles.iter().map(|(role, _)| *role)
    }

    /// Whether nothing at all is granted: no role of the person is known and there is no default
    /// role (or the roles that count hold no permission).
    pub fn is_empty(&self) -> bool {
        self.roles.iter().all(|(_, g)| {
            g.permissions
                .iter()
                .all(|permission| !self.holds(g, *permission))
        })
    }

    /// Whether any role holds `permission`, over anything.
    pub fn has(&self, permission: Permission) -> bool {
        self.roles.iter().any(|(_, g)| self.holds(g, permission))
    }

    /// The highest access tier the person may pick for a message to **any** agent (ADR 0061): over
    /// the roles that hold `agent.invoke`, the highest cap, and none when any of them has no cap.
    /// A role that cannot start an agent does not lift it. A hint for the screen (`GET /api/me`);
    /// what is checked when a message is written is [`Access::max_tier_for`].
    pub fn max_tier(&self) -> Option<AccessTier> {
        Self::highest(
            self.roles
                .iter()
                .filter(|(_, grant)| self.holds(grant, Permission::AgentInvoke))
                .map(|(_, grant)| grant.max_tier),
        )
    }

    /// The highest access tier the person may pick for a message to `agent` (ADR 0061): over the
    /// roles that hold `agent.invoke` **on that agent**, the highest cap, and none (no cap) when
    /// any of them has none. A role that does not let the person invoke the agent does not lift it.
    pub fn max_tier_for(&self, agent: &AgentId) -> Option<AccessTier> {
        Self::highest(
            self.roles
                .iter()
                .filter(|(_, grant)| self.starts(grant, agent))
                .map(|(_, grant)| grant.max_tier),
        )
    }

    /// The highest network tier the person may pick for a message to **any** agent (ADR 0062), by the
    /// rule of [`Access::max_tier`]: a hint for the screen.
    pub fn max_network_tier(&self) -> Option<NetworkTier> {
        Self::highest(
            self.roles
                .iter()
                .filter(|(_, grant)| self.holds(grant, Permission::AgentInvoke))
                .map(|(_, grant)| grant.max_network_tier),
        )
    }

    /// The highest network tier the person may pick for a message to `agent` (ADR 0062), by the rule
    /// of [`Access::max_tier_for`].
    pub fn max_network_tier_for(&self, agent: &AgentId) -> Option<NetworkTier> {
        Self::highest(
            self.roles
                .iter()
                .filter(|(_, grant)| self.starts(grant, agent))
                .map(|(_, grant)| grant.max_network_tier),
        )
    }

    /// The models of the model relay the person may use through `agent` (ADR 0063): over the roles
    /// that hold `agent.invoke` **on that agent**, every model one of them allows, and `None` (all
    /// of them) when any of them limits nothing. No model for an agent the person may not start.
    pub fn models_for(&self, agent: &AgentId) -> Option<BTreeSet<ModelId>> {
        Self::models_of(
            self.roles
                .iter()
                .map(|(_, g)| *g)
                .filter(|g| self.starts(g, agent)),
        )
    }

    /// The models of the model relay the person may use through an agent that is **asked**, whichever
    /// it is: what [`models_for`](Self::models_for) leaves for every agent they may start. An ask is
    /// made while no person is there to be checked, so the narrowest answer goes with their message.
    pub fn models_asked(&self) -> Option<BTreeSet<ModelId>> {
        let grants: Vec<&RoleGrant> = self
            .roles
            .iter()
            .map(|(_, grant)| *grant)
            .filter(|grant| self.holds(grant, Permission::AgentInvoke))
            .collect();
        let named = grants.iter().flat_map(|grant| match &grant.agents {
            AgentScope::All => Vec::new(),
            AgentScope::Only(ids) => ids.iter().collect(),
        });
        // an agent no role names: only the roles over every agent let the person start it
        let unnamed = || {
            grants
                .iter()
                .copied()
                .filter(|g| g.agents == AgentScope::All)
        };
        let mut left = (unnamed().next().is_some() || grants.is_empty())
            .then(|| Self::models_of(unnamed()))
            .flatten();
        for models in named.filter_map(|agent| self.models_for(agent)) {
            left = Some(match left {
                Some(left) => &left & &models,
                None => models,
            });
        }
        left
    }

    /// Every model one of `grants` allows, `None` when one of them limits nothing.
    fn models_of<'g>(grants: impl Iterator<Item = &'g RoleGrant>) -> Option<BTreeSet<ModelId>> {
        let mut allowed = BTreeSet::new();
        for grant in grants {
            allowed.extend(grant.models.as_ref()?.iter().cloned());
        }
        Some(allowed)
    }

    /// Whether `grant` is one that lets the person start `agent`. No role's `agents` names a cloud
    /// agent (its audience keeps it, [`Access::check_scope`]), so every role that may start an agent
    /// counts for one: a cap holds there too.
    fn starts(&self, grant: &RoleGrant, agent: &AgentId) -> bool {
        self.holds(grant, Permission::AgentInvoke)
            && (grant.agents.admits(agent) || CloudAgentId::parse(agent.as_str()).is_ok())
    }

    /// The highest of some caps, `None` (no cap) when one of them is none, or when there are none.
    fn highest<T: Ord>(caps: impl Iterator<Item = Option<T>>) -> Option<T> {
        let mut highest: Option<T> = None;
        for cap in caps {
            let cap = cap?;
            highest = Some(match highest {
                Some(h) => h.max(cap),
                None => cap,
            });
        }
        highest
    }

    /// The scope of `permission` when a role holds it: [`Scope::Own`] for one over threads;
    /// `None` when no role holds it or it has no scope (see [`Permission::is_scoped`]).
    pub fn scope(&self, permission: Permission) -> Option<Scope> {
        (self.has(permission) && permission.is_scoped()).then_some(Scope::Own)
    }

    /// The agents `permission` (`agent.read` or `agent.invoke`) is about, over every role that
    /// holds it: no agent when none does.
    pub fn agents(&self, permission: Permission) -> AgentScope {
        self.roles
            .iter()
            .filter(|(_, g)| self.holds(g, permission))
            .fold(AgentScope::Only(BTreeSet::new()), |all, (_, g)| {
                all.union(g.agents.clone())
            })
    }

    /// Every permission held, with its scope when it has one, in the order of [`Permission::ALL`].
    pub fn permissions(&self) -> Vec<(Permission, Option<Scope>)> {
        Permission::ALL
            .into_iter()
            .filter(|p| self.has(*p))
            .map(|p| (p, self.scope(p)))
            .collect()
    }

    /// Whether the person may use `permission` on `resource`. Any one role may say yes; a
    /// permission asked of a resource of another kind is no.
    ///
    /// **For an agent this is the one rule of ADR 0045, decision 1.4**: some role grants the
    /// permission over the agent's id, **and** the agent's audience lets the person in
    /// ([`meets_audience`](Self::meets_audience)). Every check of an agent goes through here.
    pub fn allows(&self, permission: Permission, resource: &Resource<'_>) -> bool {
        self.granted(permission, resource) && self.audience_allows(resource)
    }

    /// Whether some role grants `permission` over `resource` (the roles' half of [`allows`](Self::allows)).
    fn granted(&self, permission: Permission, resource: &Resource<'_>) -> bool {
        // A person's own cloud agent is for its owner, and for the members the owner invited, by its
        // audience (ADR 0131, amendments 12 and 13):
        // the roles' `agents` scope is not asked, any role holding the permission is enough.
        if let Resource::Agent {
            audience: AgentAudience::Owner(_) | AgentAudience::Shared { .. },
            ..
        } = resource
            && matches!(permission, Permission::AgentRead | Permission::AgentInvoke)
        {
            return self.has(permission);
        }
        self.roles
            .iter()
            .any(|(_, grant)| self.grant_allows(grant, permission, resource))
    }

    /// Whether the audience of an agent resource lets the person in; true for every other
    /// resource, which has none.
    fn audience_allows(&self, resource: &Resource<'_>) -> bool {
        match resource {
            Resource::Agent { audience, .. } => self.meets_audience(audience),
            Resource::Thread { .. } | Resource::SharedThread { .. } | Resource::Anything => true,
        }
    }

    /// Whether `audience` lets the person in (ADR 0045, decision 1.4): it is the deployment's own
    /// agent's ([`AgentAudience::Static`]), or `"*"`, or it holds one of the values of the roles
    /// claim the credential carried (byte for byte, whether the policy knows that role or not), or
    /// a role of the person holds `admin`. An agent with no audience is therefore for
    /// administrators only.
    ///
    /// This is half of [`allows`](Self::allows) and never enough on its own: it says nothing of
    /// `auth.roles`.
    pub fn meets_audience(&self, audience: &AgentAudience) -> bool {
        match audience {
            AgentAudience::Static | AgentAudience::Everyone => true,
            AgentAudience::AdminsOnly => self.has(Permission::Admin),
            // The owner and nobody else: no administrator bypass.
            AgentAudience::Owner(owner) => AgentOwner::of(&self.user) == *owner,
            // The owner and the people they invited: no administrator bypass either.
            AgentAudience::Shared { owner, members } => {
                AgentOwner::of(&self.user) == *owner || members.contains(&self.user)
            }
            AgentAudience::Roles(wanted) => {
                self.has(Permission::Admin)
                    || self
                        .claims
                        .iter()
                        .any(|role| wanted.contains(role.as_str()))
            }
        }
    }

    /// [`check`](Self::check) with the roles' half only, for an agent known by its id alone: the
    /// question that can be asked before the registry is, so that what a role's `agents` refuse is
    /// refused for every id alike, listed or not. **It never lets a person use an agent a registry
    /// lists**: when the registry's entry is at hand, ask [`check`](Self::check) with it.
    ///
    /// # Errors
    /// As [`check`](Self::check), without [`Denied::Audience`].
    pub fn check_scope(&self, permission: Permission, id: &AgentId) -> Result<(), Denied> {
        // A cloud agent's id is not named by any role's `agents`: its audience keeps it to its
        // owner and their members, so only the permission is asked here.
        if matches!(permission, Permission::AgentRead | Permission::AgentInvoke)
            && CloudAgentId::parse(id.as_str()).is_ok()
        {
            return if self.has(permission) {
                Ok(())
            } else {
                Err(Denied::Permission(permission))
            };
        }
        self.check(
            permission,
            &Resource::Agent {
                id,
                audience: &AgentAudience::Static,
            },
        )
    }

    fn grant_allows(
        &self,
        grant: &RoleGrant,
        permission: Permission,
        resource: &Resource<'_>,
    ) -> bool {
        if !self.holds(grant, permission) {
            return false;
        }
        match (permission, resource) {
            (
                Permission::ThreadRead | Permission::ThreadWrite | Permission::ArtifactRead,
                Resource::Thread { owner },
            ) => **owner == self.user,
            // Sharing is the owner's act, over their own thread.
            (Permission::ThreadShare, Resource::Thread { owner }) => **owner == self.user,
            // Erasing is the owner's act, over their own thread.
            (Permission::ThreadDelete, Resource::Thread { owner }) => **owner == self.user,
            // The link is the grant: any role that reads, at any scope, reads a thread that is
            // effectively shared with signed-in people or wider. Nothing else is granted over it.
            (
                Permission::ThreadRead | Permission::ArtifactRead,
                Resource::SharedThread { effective },
            ) => *effective >= Visibility::Internal,
            // Starting a thread is not about anyone's: it is a thread of the person's own.
            (Permission::ThreadWrite, Resource::Anything) => true,
            (Permission::AgentRead | Permission::AgentInvoke, Resource::Agent { id, .. }) => {
                grant.agents.admits(id)
            }
            (Permission::AgentRead | Permission::AgentInvoke, Resource::Anything) => {
                // "Some agent", as far as the role goes: the listing, then filtered by agent.
                match &grant.agents {
                    AgentScope::All => true,
                    AgentScope::Only(ids) => !ids.is_empty(),
                }
            }
            (Permission::Admin, Resource::Anything) => true,
            // Adding a server is not about anyone's: it is a server of the person's own.
            (Permission::ToolsUserAdd, Resource::Anything) => true,
            // Sharing a prompt is not about anyone's: it is a prompt of the person's own.
            (Permission::PromptsShare, Resource::Anything) => true,
            // Linking an account is not about anyone's: it is an account of the person's own.
            (Permission::AccountLink, Resource::Anything) => true,
            // Erasing an account is not about anyone's: it is the account of the person's own.
            (Permission::AccountDelete, Resource::Anything) => true,
            // Making a key is not about anyone's: it is a key of the person's own.
            (Permission::ApiKeyCreate, Resource::Anything) => true,
            // Using the kill switch: whom it stops is the application's to check.
            (Permission::PersonBlock, Resource::Anything) => true,
            // A permission asked of a resource it is not about.
            _ => false,
        }
    }

    /// [`allows`](Self::allows), saying why not.
    ///
    /// # Errors
    /// [`Denied::Permission`] when no role holds `permission`, [`Denied::OutOfScope`] when
    /// some does but none over `resource`, and [`Denied::Audience`] when one does and the audience
    /// of an agent leaves the person out.
    pub fn check(&self, permission: Permission, resource: &Resource<'_>) -> Result<(), Denied> {
        if !self.has(permission) {
            Err(Denied::Permission(permission))
        } else if !self.granted(permission, resource) {
            Err(Denied::OutOfScope(permission))
        } else if !self.audience_allows(resource) {
            Err(Denied::Audience(permission))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
