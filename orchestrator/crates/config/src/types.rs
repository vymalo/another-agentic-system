//! The keys of the configuration file ([`docs/api/config.md`](../../../../docs/api/config.md)).
//!
//! Every struct is closed (`deny_unknown_fields`, so the schema says `additionalProperties:
//! false`), camel-cased, and free of `#[serde(flatten)]` (serde does not support it together with
//! `deny_unknown_fields`). The doc comment of a key is its description in the generated JSON
//! Schema, so an editor shows it. A secret is a [`SecretRef`], never a value.
//!
//! The ranges and defaults here are the schema's too: the shape pass reports a value out of range
//! with its key path, and the rules pass checks what a range cannot say.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The default of `server.listen`.
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

/// The default of `server.internal.listen`: the port the chart publishes as `internal`, never
/// named by an Ingress or an edge route.
pub const DEFAULT_INTERNAL_LISTEN: &str = "0.0.0.0:8081";

/// The default of `server.agentListener.listen` (ADR 0122): the port the chart publishes as `agents`,
/// reached by the agents' pods alone and never named by an Ingress or an edge route.
pub const DEFAULT_AGENT_LISTEN: &str = "0.0.0.0:8082";

/// A reference to a secret: where its value is read from at startup, never the value.
///
/// `{ env: NAME }` reads the environment variable `NAME` (it must be set and not empty);
/// `{ file: PATH }` reads the file at `PATH` (a relative path is relative to the directory of the
/// configuration file; one trailing newline is cut; at most 64 KiB). A plain string where a secret
/// goes is an error.
#[derive(Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum SecretRef {
    /// The name of an environment variable that holds the secret.
    Env(String),
    /// The path of a file that holds the secret.
    File(String),
}

impl Serialize for SecretRef {
    /// As the one-entry mapping it is written as in the file, `{ env: NAME }`, in JSON and in
    /// YAML alike (the derived form would be a YAML tag).
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap as _;
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            SecretRef::Env(name) => map.serialize_entry("env", name)?,
            SecretRef::File(path) => map.serialize_entry("file", path)?,
        }
        map.end()
    }
}

impl std::fmt::Debug for SecretRef {
    /// A reference is not a secret: it prints as written in the file.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SecretRef::Env(name) => write!(f, "{{ env: {name} }}"),
            SecretRef::File(path) => write!(f, "{{ file: {path} }}"),
        }
    }
}

/// A URL that is written in the file, or read from a secret reference when a deployment keeps it
/// out of git (the gateway's address, next to its key).
///
/// A plain string is the URL itself, as it always was. `{ env: NAME }` and `{ file: PATH }` read
/// it at startup the way a [`SecretRef`] does (same trimming, same 64 KiB limit); the value read
/// is then held to the same rule a written URL is. A URL is not a secret: `--print-config` shows
/// the reference and the value is never logged as if it were public, but it is not redacted
/// as a credential either.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum UrlRef {
    /// The URL, as written in the file.
    Literal(String),
    /// Where the URL is read from at startup.
    Ref(SecretRef),
}

impl std::fmt::Debug for UrlRef {
    /// As written in the file: the URL or the reference.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UrlRef::Literal(url) => write!(f, "{url:?}"),
            UrlRef::Ref(reference) => write!(f, "{reference:?}"),
        }
    }
}

/// The configuration of the orchestrator (`version: 1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "Orchestrator configuration")]
pub struct Config {
    /// The version of this file's format. This build reads `1`.
    #[schemars(range(min = 1, max = 1))]
    pub version: u32,
    /// The process: the address it listens on, its role, the interaction surfaces it mounts.
    #[serde(default)]
    pub server: Server,
    /// Logging.
    #[serde(default)]
    pub log: Log,
    /// The Postgres database, the one place the system keeps state.
    pub database: Database,
    /// The dispatcher: the outbox rows worked at once, and the lease on them.
    #[serde(default)]
    pub dispatcher: Dispatcher,
    /// The inbox worker: timers and stored reports.
    #[serde(default)]
    pub inbox: Inbox,
    /// The agents: a file, in-process agents, the platform's registry.
    #[serde(default)]
    pub agents: Agents,
    /// The deployment's layer of the verification gate (ADR 0018).
    #[serde(default)]
    pub gate: Gate,
    /// What a step records.
    #[serde(default)]
    pub steps: Steps,
    /// Tool calls agents hold for the person's yes (ADR 0135). Absent: off.
    #[serde(default)]
    pub approvals: Approvals,
    /// Asked agents: how deep, how many and how long an agent may ask the agents the person
    /// mentioned (ADR 0026, the thread tool `ask_agent`).
    #[serde(default)]
    pub asks: Asks,
    /// Teams of agents in one chat (ADR 0074): what a hand-off waits for.
    #[serde(default)]
    pub teams: Teams,
    /// The usage ledger of the people (ADR 0065): how many months it keeps and, optionally, the
    /// prices `GET /api/me/usage` puts on a month. Absent: 24 months kept and nothing priced.
    #[serde(default)]
    pub usage: Usage,
    /// How long threads are kept (`retention.threads.days`, default 90). Absent: 90 days.
    #[serde(default)]
    pub retention: Retention,
    /// The orchestrator's own signing leaf (ADR 0126): where its certificate comes from, so that it can sign the
    /// calls it makes in its own name. Absent: no leaf, nothing is signed, and readiness depends on none.
    #[serde(default)]
    pub leaf: Leaf,
    /// The OpenAI-compatible endpoints the orchestrator asks itself (ADR 0005, ADR 0035).
    #[serde(default)]
    pub models: Models,
    /// The utility tasks that use a model: a task that is absent is off (ADR 0035).
    #[serde(default)]
    pub tasks: Tasks,
    /// The artifact store: where the files agents hand over are kept (ADR 0032). Absent: no store,
    /// and a file an agent hands over is refused with "no artifact store configured".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Artifacts>,
    /// Where a person's own credentials (the tokens and keys of the MCP servers they add) are
    /// kept, sealed (ADR 0046). Absent: no store, and nothing is kept. Read and checked by every
    /// role, and used when `userToolServers.enabled` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secrets: Option<UserSecrets>,
    /// People's own MCP servers (ADR 0046): whether they may add them, what the orchestrator may
    /// connect to for them, and the OAuth client it presents. Absent: off, and nothing changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_tool_servers: Option<UserToolServers>,
    /// The person's own agents on the platform (the `AgentProvisioner`): the Platform API's URL,
    /// which kinds are made, and what the orchestrator presents to it. Absent: off, and nothing
    /// changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisioner: Option<Provisioner>,
    /// A person's own cloud agents (ADR 0131): the kinds a person may make, the platform form of each,
    /// the models and tool servers a form may name, and an optional limit by tier. Absent: off, and
    /// every procedure answers `cloud_agents_off`. Needs `provisioner`, whose connection it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_agents: Option<CloudAgents>,
    /// A person's own model keys (ADR 0137): the providers a person may add a key for, the vault that holds the keys and
    /// the model gateway that reads them. Independent of `cloudAgents`: a person's own chats use the key whether or
    /// not Kombis are on. Absent: off, and every procedure answers `model_keys_off`. Needs the orchestrator's own
    /// leaf (`leaf`) and `auth.jwt.userClaim: sub`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_keys: Option<OwnKeys>,
    /// What the app offers a person to add to their own Kombi. Absent: nothing, and `listSkillMarketplace`
    /// and `getSkillMarketplaceItem` answer `skill_marketplace_off`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marketplace: Option<Marketplace>,
    /// Shared projects (ADR 0139, `docs/api/shared-projects-v1.md`): chats, agents and a pledge that several people
    /// share. **Off unless the section is written**: absent, every procedure of a project answers 404 `projects_off`.
    /// Not finished: leave it out until the page says what is built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects: Option<Projects>,
    /// Optional dac-plane backend for the person's own coding agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dac_plane_provisioner: Option<DacPlaneProvisioner>,
    /// What the web is told (`GET /api/config`).
    #[serde(default)]
    pub ui: Ui,
    /// What the chat surface takes of a person's message beyond its words (ADR 0128).
    #[serde(default)]
    pub chat: Chat,
    /// The thread tools: the endpoint agents call back, and the key of its tokens.
    #[serde(default)]
    pub thread_tools: ThreadTools,
    /// Who the person is, as an agent is told it (`identity/v1`, ADR 0064): the key the assertion is
    /// signed with and published under, the key of the person's pseudonym, and what each agent may be
    /// told beyond it. Absent: no agent is told who the person is. It needs `threadTools`, whose surface
    /// serves the public keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Person>,
    /// The external accounts a person may link (ADR 0064): today GitHub, through the GitHub App's user
    /// authorization. Absent: nothing can be linked, `GET /api/me/links` says `available: false` and the
    /// other procedures of the links answer 404. It needs the `secrets` section, which seals the tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
    /// Push notifications (ADR 0077): where a person's devices are told that a thread of theirs waits or
    /// ended. Absent: no device can be registered, `getConfig` has no `notifications` member and the
    /// procedures of the devices answer 404 `notifications_disabled`. It needs the `secrets` section,
    /// which seals the devices' addresses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<Push>,
    /// What deleting an account does (ADR 0098). Absent: a person cannot delete their account, and
    /// `deleteAccount` answers 404. Present: the permission `account.delete` lets a role do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<Account>,
    /// The sign-up gate (issue #295): who may use the product at all. **Off unless the section is
    /// written**: absent, nobody is gated and nothing changes. Present, even as `{}`: a person who was not
    /// invited gets 403 `signup_closed` before any thread or run is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signup: Option<Signup>,
    /// The kill switch (issue #295): an operator can stop one person from starting new work. **Off unless
    /// the section is written**: absent, no store is read, nobody is stopped and the procedures answer 404
    /// `kill_switch_disabled`. Present, even as `{}`: a person with a standing block gets 403
    /// `person_blocked` before any thread, message or fork is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kill_switch: Option<KillSwitch>,
    /// The model relay (ADR 0063, `docs/api/model-relay-v1.md`): one OpenAI-compatible chat endpoint per
    /// thread, for an agent whose card lists `model-relay/v1` and that takes its model from the
    /// orchestrator. **Off unless the section is written**: absent, no route is mounted and no agent is
    /// given one. It needs `threadTools`, whose key signs its tokens and whose `url` is its address, and
    /// `leaf.source`, which signs every call to the model gateway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_relay: Option<ModelRelay>,
    /// A person's memory (ADR 0091, `docs/api/memory-v1.md`): short notes a person writes, and which
    /// agents may read and write them. **Off unless the section is written**: absent, no store is read, no
    /// note is kept and the procedures answer 404 `memory_disabled`. Present, even as `{}`: a person may
    /// write notes, and every agent still has no grant until the person gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<PersonMemory>,
    /// What one person may use (issue #282): rules over runs at once, messages and tokens, by role, group or
    /// person, and named profiles an operator assigns. **Off unless the section is written**: absent, nothing is
    /// limited, no store is read and the assignment procedures answer 404 `limits_disabled`. Present, even as `{}`
    /// (which limits nobody until a rule is added), the rules hold. It replaces the former `auth.defaultLimits` and
    /// `auth.roles.<role>.limits`, which are refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Limits>,
    /// Sharing a thread by a revocable link (ADR 0040): the cap on what a deployment allows, the
    /// secret the links are made with, what a public reader may see. Absent: nothing can be
    /// shared (`mode: disabled`).
    #[serde(default)]
    pub sharing: Sharing,
    /// The MCP server surface (ADR 0019).
    #[serde(default)]
    pub mcp: Mcp,
    /// The CI webhook surfaces (ADR 0017).
    #[serde(default)]
    pub webhooks: Webhooks,
    /// Authentication.
    #[serde(default)]
    pub auth: Auth,
    /// The MCP servers a person may attach to a conversation (ADR 0024), in the order the web
    /// lists them. Absent or empty: nothing is attachable. At most 64.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 64))]
    pub tool_servers: Vec<ToolServer>,
    /// The public API catalogue at `/.well-known/api-catalog` (ADR 0117, RFC 9727): the APIs this
    /// deployment serves, listed with no sign-in. Absent: one entry, the resource API at `/api`, at
    /// the origin of `server.publicOrigin`, else the address the process listens on (`localhost` for
    /// an unspecified one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<Catalog>,
}

/// The public API catalogue (ADR 0117): what `GET /.well-known/api-catalog` lists. A link is an
/// absolute `http` or `https` URL or a `/path` on `baseUrl`. The process refuses to start when a link
/// names an `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator` path segment, carries a
/// user name, a password or a fragment, or when an anchor carries a query; the message names the key
/// and never the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Catalog {
    /// The public origin, `https://host[:port]`, no path, user name, password, query or fragment. It
    /// makes every `/path` of this section absolute. Absent: `server.publicOrigin`, else `http://` and
    /// the address in `server.listen` (`localhost` for an unspecified one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// The APIs, one entry for each version of each, at least one. Absent: one entry, `/api`, with
    /// `status` `/healthz` and the chat API's documentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 32))]
    pub apis: Option<Vec<CatalogApi>>,
    /// Other catalogues this one points to (the `api-catalog` relation, RFC 9727 section 4.3): an
    /// absolute URL or a `/path` on `baseUrl`. At most 16.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 16))]
    pub catalogs: Vec<String>,
    /// Seconds a client may keep the answer (default 300), 1 to 86400.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 86400))]
    pub max_age_secs: Option<u64>,
}

/// One API of the catalogue: a context of the Linkset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogApi {
    /// The API's root: an absolute URL or a `/path` on `baseUrl`; no query, no fragment, and unique in
    /// the list. A major version is its own entry and its own path (`/v1`, `/v2`).
    pub anchor: String,
    /// A name a person reads, 1 to 120 characters.
    pub title: String,
    /// `service-desc`: the machine-readable description of the API (an OpenAPI document). List one only
    /// where the document is served.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_desc: Vec<CatalogLink>,
    /// `service-doc`: the documentation a person reads. Each API needs a `serviceDesc` or a `serviceDoc`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_doc: Vec<CatalogLink>,
    /// `status`: the API's health endpoint. At least one.
    #[schemars(length(min = 1))]
    pub status: Vec<CatalogLink>,
    /// `service-meta`: other machine-readable metadata about the API.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_meta: Vec<CatalogLink>,
}

/// One link target of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogLink {
    /// An absolute `http` or `https` URL, or a `/path` on `baseUrl`.
    pub href: String,
    /// The media type of the target, such as `text/html` or `application/json`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    /// A short label, 1 to 120 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// The kinds of agent made for each person. The shared chat agent is never one of them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ProvisionedKind {
    /// A coding agent (a task to a pull request).
    Coder,
}

impl ProvisionedKind {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProvisionedKind::Coder => "coder",
        }
    }
}

/// The kinds of cloud agent a person may make (ADR 0131). Closed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum CloudAgentKindName {
    /// adam-agent with the person's instructions.
    Folder,
    /// adam-coder with a GitHub App of its own. Not built yet: the file refuses it.
    Coder,
}

impl CloudAgentKindName {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            CloudAgentKindName::Folder => "folder",
            CloudAgentKindName::Coder => "coder",
        }
    }
}

/// A person's own cloud agents (ADR 0131). **Off unless the section is present.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudAgents {
    /// The platform's agent form of each kind a person may make, at least one. The orchestrator sets
    /// `name`, `owner`, `account`, `suspend`, `title`, `description`, `tags`, `model` and the folder's
    /// `instructions.md`; the rest (the kind, the audience, the access tier) is the deployment's.
    /// **Every form carries `idleTimeout`** (ADR 0132): a string such as `10m`, `^[1-9][0-9]*[smh]$`,
    /// from `1m` to `24h`. It is passed to the platform unchanged and a person's input never sets it.
    #[schemars(length(min = 1, max = 2))]
    pub forms: BTreeMap<CloudAgentKindName, serde_json::Map<String, serde_json::Value>>,
    /// The models a form may name, in the order the app lists them, 1 to 32.
    #[schemars(length(min = 1, max = 32))]
    pub models: Vec<CloudAgentModel>,
    /// The ids of the `toolServers` a form may name, at most 64. Absent: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 64))]
    pub tool_servers: Vec<String>,
    /// The optional limit of cloud agents per person, by the tier the edge stamps. **Absent: no
    /// limit** is sent, and the platform's own setting applies (none by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<CloudAgentLimit>,
    /// The sizes of a Kombi's skills (ADR 0131, amendment 14). **Absent: the code's defaults**, 256 KiB
    /// for one skill and 8 MiB for all the skills of one cloud agent. The count, 1000, is not set here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<CloudAgentSkills>,
}

/// A person's own model keys (ADR 0137). **Off unless the section is present.** The key is written to the vault and
/// read by the model gateway alone; no key is in this file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnKeys {
    /// The providers a person may add a key for: 1 to 16 names of 1 to 32 characters of `a-z`, `0-9` and `-`, unique.
    /// The model gateway has an adapter and a fixed host for each; a person names none.
    #[schemars(length(min = 1, max = 16))]
    pub providers: Vec<String>,
    /// The vault that holds the keys. The orchestrator writes and deletes; it cannot read.
    pub vault: OwnKeysVault,
    /// The model gateway that reads the keys and serves the calls.
    pub gateway: OwnKeysGateway,
    /// How many keys a person may offer in an hour, those that pass and those that do not (default 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 1000))]
    pub offers_per_hour: Option<u32>,
    /// How many seconds a set or a delete waits for the person's other one (default 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 60))]
    pub lock_wait_secs: Option<u32>,
    /// Allows an `http://` vault address, for a development stack. **Refused when `server.environment` is `production`.** A key
    /// travels in the body of the write to the vault, so a deployment speaks `https` only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_insecure: bool,
}

/// The vault of people's own model keys: an OpenBao (or Vault) KV v2 mount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnKeysVault {
    /// The vault's address: an `https` URL with a host and no user name, password, query or fragment.
    #[schemars(length(min = 1, max = 2048))]
    pub address: String,
    /// A file of PEM certificates the vault's certificate is checked against, besides the system's roots. Relative to the
    /// configuration file's directory, read at start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub ca_file: Option<String>,
    /// The KV v2 mount (default `secret`).
    #[serde(default = "default_github_apps_kv_mount")]
    #[schemars(length(min = 1, max = 128))]
    pub mount: String,
    /// The path under the mount the keys are under (default `people`).
    #[serde(default = "default_own_keys_prefix")]
    #[schemars(length(min = 1, max = 128))]
    pub path_prefix: String,
    /// The Kubernetes auth method's mount (default `kubernetes`).
    #[serde(default = "default_pki_kubernetes_mount")]
    #[schemars(length(min = 1, max = 128))]
    pub kubernetes_mount: String,
    /// The role the pod logs in as. It carries the write-only policy of `crates/model-keys-openbao/docs/openbao-policy.md`.
    #[schemars(length(min = 1, max = 128))]
    pub auth_role: String,
    /// The file the pod's service-account token is read from, at each login (default
    /// `/var/run/secrets/kubernetes.io/serviceaccount/token`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub service_account_token_file: Option<String>,
    /// Seconds each request may take (default 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 60))]
    pub timeout_secs: Option<u32>,
}

/// The model gateway's internal listener, which the orchestrator calls about people's keys. Each call is signed with the
/// orchestrator's own leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnKeysGateway {
    /// The internal listener's address: an `http` or `https` URL with a host and no user name, password, query or
    /// fragment. It follows the rule of the orchestrator's connection to the model gateway for a model call: the internal API
    /// carries no key (a vault id and a version), every call is signed, and the network policy limits the port.
    #[schemars(length(min = 1, max = 2048))]
    pub url: String,
    /// The name every signed call is bound to. **It must equal the gateway's own `identity.signedAgents.audience`**: the
    /// gateway refuses a call that names another. There is no default, because the address does not say it.
    #[schemars(length(min = 1, max = 253))]
    pub audience: String,
    /// A file of PEM certificates the gateway's certificate is checked against, besides the system's roots. Relative to
    /// the configuration file's directory, read at start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub ca_file: Option<String>,
}

fn default_own_keys_prefix() -> String {
    "people".to_owned()
}

/// The skills catalogue (`marketplace`): skills a person may browse and add to their own Kombi. Read only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Marketplace {
    /// The skills, at most 1000. Each is a folder in the Agent Skills format: a `SKILL.md` whose frontmatter
    /// has the skill's `name` and `description` and whose body is the skill's text, and optional
    /// `references/` and `assets/` folders of text files. The orchestrator reads them once, at start, and
    /// refuses to start when one breaks the rules of a skill in a Kombi's form (`cloudAgents.skills`
    /// sizes included). The folders are the deployment's: bake them into the image or mount them.
    #[schemars(length(max = 1000))]
    pub skills: Vec<MarketplaceSkill>,
}

/// One skill of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarketplaceSkill {
    /// The id a call names: 1 to 64 of `a-z`, `0-9` and `-`, unique. It need not be the skill's name.
    #[schemars(length(min = 1, max = 64))]
    pub id: String,
    /// The skill's folder, absolute or relative to the working directory of the process.
    #[schemars(length(min = 1))]
    pub path: String,
}

/// The sizes of a Kombi's skills. The size of one skill is an open question of ADR 0131
/// (amendment 14): the default is the recommended 256 KiB, and a deployment may change it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudAgentSkills {
    /// The most bytes of one skill, its description, text and files together: 1 KiB to 16 MiB.
    /// Absent: 262144 (256 KiB).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1024, max = 16_777_216))]
    pub max_skill_bytes: Option<u32>,
    /// The most bytes of all the skills of one cloud agent: 1 KiB to 64 MiB, not less than
    /// `maxSkillBytes`. Absent: 8388608 (8 MiB).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1024, max = 67_108_864))]
    pub max_total_bytes: Option<u32>,
    /// Whether each person has a library of skills of their own, apart from their cloud agents (ADR 0140): at
    /// most 1000 skills and 64 MiB together, each held to `maxSkillBytes`. Absent or `false`: there is none, and its
    /// procedures answer `skill_library_off`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub library: bool,
}

/// A model a person may pick for a cloud agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudAgentModel {
    /// The id a form names: 1 to 64 of `a-z`, `0-9`, `.`, `_` and `-`, unique.
    #[schemars(length(min = 1, max = 64))]
    pub id: String,
    /// What the app shows, 1 to 80 characters.
    #[schemars(length(min = 1, max = 80))]
    pub label: String,
    /// The platform's `ModelEndpoint` by name (`model.endpoint` of the form).
    #[schemars(length(min = 1, max = 253))]
    pub endpoint: String,
    /// The alias the endpoint serves (`model.model` of the form).
    #[schemars(length(min = 1, max = 253))]
    pub model: String,
}

/// The limit of cloud agents per person, by tier (ADR 0131, decision 4). The names and numbers are the
/// deployment's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudAgentLimit {
    /// The header of the edge's stamp that carries the person's tier: lower case, `x-` and letters,
    /// digits and `-`. Read only on a request the edge authenticated.
    #[schemars(length(min = 3, max = 64))]
    pub tier_header: String,
    /// The limit of each tier, each at least 1. A tier: 1 to 64 of `a-z`, `0-9`, `.`, `_` and `-`.
    #[serde(default)]
    pub tiers: BTreeMap<String, u32>,
    /// The limit of a person whose tier is not in `tiers`, or who has none (fail closed), at least 1.
    #[schemars(range(min = 1))]
    pub unknown: u32,
}

/// What the orchestrator presents to the Platform API: a bearer token from a development issuer, or
/// its workload certificate on the TLS connection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ProvisionerCredentials {
    /// A token from an OIDC issuer by the OAuth `client_credentials` grant, with the extension
    /// parameters of the local stack's `mock-oidc` (`user`, `audience`, `roles`). A development
    /// adapter: use another in a deployment.
    #[serde(rename_all = "camelCase")]
    DevOidc {
        /// The issuer's token endpoint (`http` or `https`, no user name or password).
        token_url: String,
        /// The client id.
        client_id: String,
        /// The client secret.
        client_secret: SecretRef,
        /// The user the token is for (a `mock-oidc` extension), none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user: Option<String>,
        /// The audience (a `mock-oidc` extension), none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audience: Option<String>,
        /// The roles of the token (a `mock-oidc` extension), none: the user's own. The token
        /// must carry `platform:agents.own`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roles: Option<Vec<String>>,
    },
    /// The orchestrator's **workload certificate**, presented on the TLS connection to the platform
    /// (ANR-809): a client-authentication certificate signed by an OpenBao PKI role over the pod's
    /// Kubernetes service-account login, its key made in memory and renewed before it expires.
    /// Nothing is sent without it, and no `Authorization` header is. Needs an `https`
    /// `provisioner.url` and no secret: the service-account token is read from its file at each
    /// login.
    #[serde(rename_all = "camelCase")]
    OpenbaoPki {
        /// OpenBao's address: an `https` URL with a host and no user name, password, query or
        /// fragment (the service-account token goes to it).
        #[schemars(length(min = 1, max = 2048))]
        address: String,
        /// A file of PEM certificates OpenBao's certificate is checked against, besides the system's
        /// own roots (a private authority). Absent: the system's roots alone. Relative to the
        /// configuration file's directory, read at startup.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(length(min = 1, max = 1024))]
        ca_file: Option<String>,
        /// The Kubernetes auth method's mount (default `kubernetes`).
        #[serde(default = "default_pki_kubernetes_mount")]
        #[schemars(length(min = 1, max = 128))]
        kubernetes_mount: String,
        /// The role of that method the pod's service account logs in as.
        #[schemars(length(min = 1, max = 128))]
        auth_role: String,
        /// The file the pod's service-account token is read from, at each login (an absolute path;
        /// default `/var/run/secrets/kubernetes.io/serviceaccount/token`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(length(min = 1, max = 1024))]
        service_account_token_file: Option<String>,
        /// The PKI secrets engine's mount: parts of `A-Z a-z 0-9 . _ -` joined by `/`.
        #[schemars(length(min = 1, max = 128))]
        pki_mount: String,
        /// The PKI role that signs this certificate: its own, for this one use, with client
        /// authentication only (ADR 0110).
        #[schemars(length(min = 1, max = 128))]
        pki_role: String,
        /// The SPIFFE id the certificate must carry as its one name, `spiffe://<trust domain>/<path>`
        /// in the plain form (lower-case host, no port, query or fragment).
        #[schemars(length(min = 1, max = 2048))]
        spiffe_id: String,
        /// The life asked of each certificate in seconds, 60 to 604800 (default 86400): with no
        /// revocation list, a certificate's life is its revocation window. The role's `max_ttl` may
        /// cut it.
        #[serde(default = "default_pki_ttl_secs")]
        #[schemars(range(min = 60, max = 604_800))]
        ttl_secs: u64,
        /// A certificate is renewed once it has this many seconds left (default 28800); less than
        /// `ttlSecs`.
        #[serde(default = "default_pki_renewal_margin_secs")]
        #[schemars(range(min = 1, max = 604_799))]
        renewal_margin_secs: u64,
        /// A file of PEM certificates the platform's listener is checked against, besides the
        /// system's own roots (a private authority). Absent: the system's roots alone. Relative to
        /// the configuration file's directory, read at startup.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(length(min = 1, max = 1024))]
        server_ca_file: Option<String>,
    },
}

fn default_pki_kubernetes_mount() -> String {
    "kubernetes".to_owned()
}

const fn default_pki_ttl_secs() -> u64 {
    86_400
}

const fn default_pki_renewal_margin_secs() -> u64 {
    28_800
}

/// The default of `provisioner.requestTimeoutSecs`.
pub const DEFAULT_PROVISIONER_REQUEST_SECS: u64 = 5;
/// The default of `provisioner.readyTimeoutSecs`.
pub const DEFAULT_PROVISIONER_READY_SECS: u64 = 120;

const fn default_provisioner_request_secs() -> u64 {
    DEFAULT_PROVISIONER_REQUEST_SECS
}

const fn default_provisioner_ready_secs() -> u64 {
    DEFAULT_PROVISIONER_READY_SECS
}

/// A person's own agents on the platform. **Off unless the section is present.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provisioner {
    /// The Platform API's base URL, `http` or `https`, with a host and no user name or password.
    pub url: String,
    /// The kinds made for each person (`coder`), at least one, each once.
    /// The shared chat agent is never provisioned.
    #[schemars(length(min = 1, max = 3))]
    pub kinds: Vec<ProvisionedKind>,
    /// The agent form of each kind (the platform's form without `name`, `owner`, `account` and `suspend`),
    /// one for every kind in `kinds`.
    #[serde(default)]
    pub forms: BTreeMap<ProvisionedKind, serde_json::Map<String, serde_json::Value>>,
    /// What the orchestrator presents to the platform.
    pub credentials: ProvisionerCredentials,
    /// Seconds one request to the platform may take, 1 to 60 (default 5).
    #[serde(default = "default_provisioner_request_secs")]
    #[schemars(range(min = 1, max = 60))]
    pub request_timeout_secs: u64,
    /// Seconds to wait for a made or resumed agent to be ready, 1 to 600 (default 120).
    #[serde(default = "default_provisioner_ready_secs")]
    #[schemars(range(min = 1, max = 600))]
    pub ready_timeout_secs: u64,
}

/// The dac-plane backend of the orchestrator's agent provisioner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DacPlaneProvisioner {
    /// HTTPS origin of the Surface API.
    pub surface_url: String,
    /// HTTPS origin of the A2A gateway.
    pub a2a_url: String,
    /// Dedicated dac-plane tenant UUID.
    pub tenant_id: String,
    /// Registered dac-plane runtime provider UUID.
    pub runtime_provider_id: String,
    /// Registered dac-plane environment provider UUID.
    pub environment_provider_id: String,
    /// Purpose of the coding agent.
    #[schemars(length(min = 1))]
    pub role: String,
    /// Standing instructions for the coding agent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub instructions: String,
    /// File containing a current scoped service bearer, re-read when making requests.
    #[schemars(length(min = 1))]
    pub bearer_token_file: String,
    /// Optional private CA file for the Surface API and the pinned A2A gateway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub ca_file: Option<String>,
    /// dac-plane owner keys. An empty list selects every owner in a dac-plane-only deployment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    /// Seconds one request to dac-plane may take (default 5).
    #[serde(default = "default_provisioner_request_secs")]
    #[schemars(range(min = 1, max = 60))]
    pub request_timeout_secs: u64,
    /// Seconds to make or resume an agent and verify its A2A endpoint (default 120).
    #[serde(default = "default_provisioner_ready_secs")]
    #[schemars(range(min = 1, max = 600))]
    pub ready_timeout_secs: u64,
}

/// What this process runs. A closed enum owned by the host library (`adam-host`); the names are
/// the same for every host. `all`: the control plane and the workers, in one process.
/// `control-plane`: the HTTP server, the resource API and the surfaces, no dispatcher. `worker`:
/// the dispatcher, and a router with only `/healthz` and `/readyz`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    /// The control plane and the workers, in one process.
    #[default]
    All,
    /// The HTTP server, the resource API and the surfaces; no dispatcher.
    ControlPlane,
    /// The dispatcher, and a router with only `/healthz` and `/readyz`.
    Worker,
}

impl Role {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            Role::All => "all",
            Role::ControlPlane => "control-plane",
            Role::Worker => "worker",
        }
    }

    /// Whether this process serves the HTTP routes (and so mounts the surfaces).
    pub const fn runs_control_plane(self) -> bool {
        matches!(self, Role::All | Role::ControlPlane)
    }
}

/// An interaction surface: a set of HTTP routes the orchestrator can mount. `agui`: the AG-UI
/// routes the web speaks (ADR 0012). `mcp`: the MCP server at `/mcp` (ADR 0019; needs
/// `mcp.allowedHosts`). `thread-tools`: the per-thread MCP endpoint
/// (`thread-tools/v1`; needs `threadTools.url` and `secret`). `webhook-generic`: `POST
/// /webhooks/ci`, the generic signed CI report (needs `webhooks.generic`). `webhook-github`:
/// `POST /webhooks/github`, GitHub's own deliveries (needs `webhooks.github`). `webhook-github-apps`: `POST
/// /github/apps/{hook}/webhook`, the deliveries of each person's GitHub App (needs `webhooks.githubApps` and
/// `provisioner`, ADR 0136).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    /// The AG-UI routes the web speaks (ADR 0012).
    Agui,
    /// The MCP server at `/mcp` (ADR 0019). Needs `mcp.allowedHosts`.
    Mcp,
    /// The per-thread MCP endpoint (`thread-tools/v1`). Needs `threadTools.url` and `secret`.
    ThreadTools,
    /// `POST /webhooks/ci`, the generic signed CI report. Needs `webhooks.generic`.
    WebhookGeneric,
    /// `POST /webhooks/github`, GitHub's own deliveries. Needs `webhooks.github`.
    WebhookGithub,
    /// `POST /github/apps/{hook}/webhook`, the deliveries of each person's GitHub App (ADR 0136). Needs
    /// `webhooks.githubApps` and `provisioner`.
    WebhookGithubApps,
}

impl Surface {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            Surface::Agui => "agui",
            Surface::Mcp => "mcp",
            Surface::ThreadTools => "thread-tools",
            Surface::WebhookGeneric => "webhook-generic",
            Surface::WebhookGithub => "webhook-github",
            Surface::WebhookGithubApps => "webhook-github-apps",
        }
    }
}

/// The process: where it listens, what it runs, what it mounts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Server {
    /// The socket address to listen on (default `0.0.0.0:8080`). Replaces `LISTEN_ADDR`.
    #[serde(default = "default_listen")]
    pub listen: String,
    /// What this process runs (default `all`). `ORCH_ROLE` and `--role` stay as a process
    /// override: a control plane and its workers share one file.
    #[serde(default)]
    pub role: Role,
    /// Names this replica in outbox leases (default `$HOSTNAME-<uuid>`). `ORCH_INSTANCE_ID` and
    /// `--instance-id` stay as a process override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub instance_id: Option<String>,
    /// The surfaces to mount, as far as the build has them (default `[agui]`). Replaces
    /// `ORCH_SURFACES`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub surfaces: Option<Vec<Surface>>,
    /// The deployment's canonical API origin, the audience a person's signed prompt is made for (ADR
    /// 0087, decision 2): a device signs for this origin and the model gateway checks it against its own
    /// audience, which must be the same. The orchestrator does not read it for the envelope, and it is
    /// **never** taken from a request (`Host` and `X-Forwarded-*` included); a signing app takes it from
    /// its own configuration. Written in its normal form: `http`
    /// or `https`, a lower-case host (an international name as punycode), a port only when it is not the
    /// scheme's default, and nothing after it, not even a slash, for example
    /// `https://chat.example.com`; a `production` process takes `http` only for the loopback.
    /// **Required when `auth.signingClients` lists a client** (absent or empty, the process does not
    /// start); with none listed it may be absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_origin: Option<String>,
    /// The public origin of the chat, for example `https://chat.example.com`: the MCP surface
    /// gives `start_job` a `web_url` from it. Replaces `ORCH_PUBLIC_URL`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    /// Seconds a graceful shutdown may take (default 15). Replaces `SHUTDOWN_GRACE_SECS`.
    #[serde(default = "default_shutdown_grace_secs")]
    #[schemars(range(min = 1))]
    pub shutdown_grace_secs: u64,
    /// `development` (default) or `production`. A `production` process refuses
    /// `auth.mode: proxy_header` (and so `auth.devUser`): the identity header is only as good as
    /// the proxy that strips it (ADR 0033).
    #[serde(default)]
    pub environment: Environment,
    /// Calls from a page of another origin (CORS, ADR 0047): the desktop and mobile apps, or a web
    /// served elsewhere. Absent: no CORS header is sent, and a browser refuses every cross-origin
    /// call, which is what the web on the edge's own origin needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cors: Option<ServerCors>,
    /// The lowest application version this deployment serves: one to four dotted decimal numbers
    /// (`1.4.0`). A client states its version in the request header `X-Client-Version`; a request
    /// of the resource API from a lower version, or from a client that states none or an unreadable
    /// one, is refused with the problem `client_update_required` (status 426), which the
    /// application shows as "update the application" (`docs/api/client-version.md`). Absent: no
    /// client is refused. A hard cutover raises it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_client_version: Option<String>,
    /// The path every route of the orchestrator is served under but the probes (`/healthz`,
    /// `/readyz`) and the metrics (`/metrics`), so that several services can share one host
    /// behind an edge. Default `/`: the routes are where they always were (`/api`, `/agui`, ...).
    /// `/chat` serves `/chat/api/...`, `/chat/agui/...` and the rest, and nothing at the old paths.
    /// It starts with `/`, has no trailing slash (but `/` itself), and no empty, `.` or `..`
    /// segment, query, fragment, percent sign or space. See `docs/api/config.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_path: Option<String>,
    /// What one page of a thread's history may hold (ADR 0059, `docs/api/history.md`).
    #[serde(default)]
    pub history: ServerHistory,
    /// The **internal listener** of the credential broker's run routes (ADR 0084 decision 5): a
    /// second port, never through the edge, that serves `POST /internal/runs`,
    /// `DELETE /internal/runs/{run}` and `GET /internal/runs/{run}/lease` and nothing else. Absent:
    /// no second listener.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<ServerInternal>,
    /// The **agents' listener** (ADR 0122): a second port that serves the thread-tools endpoint
    /// (`/thread-tools/{threadId}/mcp`) and nothing else, at the root (`server.basePath` does not
    /// apply), and that never reads the edge's stamp. With it, `server.listen` no longer serves the
    /// thread tools, so a deployment admits only the edge to the API port and only the agents to
    /// this one. **Required with `auth.mode` `edge` or `jwt_or_edge` while the thread-tools
    /// surface is mounted**, and refused without that surface (it would serve nothing). Absent: no
    /// second listener, and the thread tools are on `server.listen` as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_listener: Option<ServerAgentListener>,
}

/// The agents' listener (`server.agentListener`, ADR 0122): its own address. Only a process that
/// serves routes binds it, so a worker that shares the file opens nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAgentListener {
    /// The socket address to listen on (default `0.0.0.0:8082`). It must differ from
    /// `server.listen` and `server.internal.listen`: one process cannot bind two listeners on one
    /// address.
    #[serde(default = "default_agent_listen")]
    pub listen: String,
    /// Serve the thread tools over TLS: a PEM certificate chain and its private key, read once at
    /// start (a renewed certificate takes a restart). Absent: plain `http`, which an agent refuses
    /// at an address that is not its own machine, so a deployment whose agents run in other pods
    /// sets this and gives `threadTools.url` an `https` address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<ServerAgentTls>,
    /// Check each agent's signature on the thread tools (ADR 0126, decision 3): every call must carry a
    /// `Request-Signature` made by a leaf of kind `agent`, checked against the identity provider's sealed
    /// records in its Redis. The per-thread token stays the capability. Absent: the token alone, as before. Needs the
    /// agents to sign (adam-rs W5): turn it on only when they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify: Option<ServerAgentVerify>,
}

/// `server.agentListener.verify` (ADR 0126, decision 3): where an agent's signature is checked against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAgentVerify {
    /// The identity provider's Redis, the one the edge reads: the sealed records and the deny lists are read here, and
    /// this process's own replay claims and counters are written under `replayPrefix`.
    pub redis: ServerAgentVerifyRedis,
    /// The identity provider's Ed25519 public keys that seal the records, 1 to 4, each 32 bytes in base64url (no
    /// padding). The first is the current one; a second is the old key while the provider rotates.
    pub idp_keys: Vec<String>,
    /// The audience an agent's signature must name: the listener's origin as the agents are told it (for example
    /// `https://aas-orchestrator.aas-orchestrator.svc:8082`).
    pub audience: String,
    /// The prefix of the identity provider's records and deny lists (default `edge:`, the edge's).
    #[serde(default = "default_verify_records_prefix")]
    pub records_prefix: String,
    /// The prefix of this process's replay claims and counters (default `orchestrator:`). Give the Redis user of this
    /// process write access to it and read access to `recordsPrefix` only.
    #[serde(default = "default_verify_replay_prefix")]
    pub replay_prefix: String,
}

/// `server.agentListener.verify.redis`: the identity provider's Redis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAgentVerifyRedis {
    /// The URL, `redis://` or `rediss://`, with the user and password: a reference, never a value.
    pub url: SecretRef,
    /// The URL is a seed node of a Redis cluster (default false).
    #[serde(default)]
    pub cluster: bool,
    /// The path of a PEM file with the CA a `rediss://` server's certificate is checked against, beside the default
    /// roots. Absent: the default roots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_file: Option<String>,
}

fn default_verify_records_prefix() -> String {
    "edge:".to_owned()
}

fn default_verify_replay_prefix() -> String {
    "orchestrator:".to_owned()
}

/// `server.agentListener.tls`: the certificate the agents' listener presents. No client
/// certificate is asked for: the agents authenticate with the grant's token, as before.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAgentTls {
    /// The path of the PEM file with the certificate chain, the server's own certificate first.
    pub cert_file: String,
    /// The path of the PEM file with the private key (PKCS#8, PKCS#1 or SEC1).
    pub key_file: String,
}

/// The internal listener the run routes are served on (ADR 0084 decision 5): its own address, the
/// orchestrator's bearer token (the bind and the unbind), one token per agent (the lease) and, when
/// the deployment runs the operator's meter, the meter's (the account, ADR 0108) and, when it runs the
/// injector, the injector's (the lease, ADR 0084).
/// Every token is a reference; a value is never in the file. Only a process that serves routes
/// binds it, so a worker that shares the file reads and checks the section and opens nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerInternal {
    /// The socket address to listen on (default `0.0.0.0:8081`). It must differ from
    /// `server.listen`: one process cannot bind two listeners on one address.
    #[serde(default = "default_internal_listen")]
    pub listen: String,
    /// The orchestrator's own bearer token, the one `POST /internal/runs` and
    /// `DELETE /internal/runs/{run}` present. At least 32 bytes.
    pub token: SecretRef,
    /// The token of each agent, by agent id: the one `GET /internal/runs/{run}/lease` presents, and
    /// it may lease only the runs bound to it. At least 32 bytes each, and no two the same.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub agents: BTreeMap<String, SecretRef>,
    /// The token of the operator's pod-minute meter: the one caller of
    /// `GET /internal/runs/{run}/account`, which answers the person's identity-provider `sub`
    /// (ADR 0108). **Refused unless `auth.jwt.userClaim` is `sub`** (exit 78 naming this key): a
    /// deployment that keys its people by e-mail has no account to give the meter. At least 32
    /// bytes, and not the token of another caller. Absent: nobody may ask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meter: Option<SecretRef>,
    /// The token of the service that erases a person's account when they delete it: the one caller of
    /// `DELETE /internal/accounts/{account}`, and it may do nothing else. It names the account by the
    /// identity provider's `sub`. **Refused without `account.erase`, and unless people are known by
    /// their `sub`** (exit 78 naming this key): any other deployment would erase nothing and say it
    /// had. At least 32 bytes, and not the token of another caller. Absent: there is no such route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eraser: Option<SecretRef>,
    /// The token of the service through which an operator's staff block a person: the one caller of
    /// `POST /internal/blocks` and `POST /internal/blocks/lift`, and it may do nothing else. It names the
    /// person by the identity provider's `sub`, and the staff member for the record. **Refused without
    /// `killSwitch`, and unless people are known by their `sub`** (exit 78 naming this key): any other
    /// deployment would block nobody and say it had. At least 32 bytes, and not the token of another caller.
    /// Absent: there is no such route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<SecretRef>,
    /// The token of the service through which an operator's support staff read the reports on an answer: the one
    /// caller of `GET /internal/answer-reports` and `/{id}`, and it may do nothing else. The list holds no question,
    /// answer or note; one report holds all three. Neither names the person. At least 32 bytes, and not the token of another caller. Absent: there is no such
    /// route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_reader: Option<SecretRef>,
    /// The token of the service that counts what a shared project uses: the one caller of
    /// `POST /internal/projects/access`, and it may do nothing else. It names a person by the identity provider's
    /// `sub`. **Refused without `projects`, and unless people are known by their `sub`** (exit 78 naming this key).
    /// At least 32 bytes, and not the token of another caller. Absent: there is no such route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_reader: Option<SecretRef>,
    /// The token of the model-credential injector (ADR 0084 decision 2, ADR 0101 amended
    /// 2026-11-30): the one caller besides the orchestrator and the run's own agent that may read
    /// `GET /internal/runs/{run}/lease`, and it may do nothing else. At least 32 bytes, and not the
    /// token of another caller. Absent: no injector may ask, and its every lease lookup is a `401`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub injector: Option<SecretRef>,
}

/// The bounds of a page of a thread's history (`server.history`, ADR 0059): the route
/// `GET /agui/threads/{threadId}/history` and its two shared variants. The newest chain of a page is
/// returned whole whatever its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerHistory {
    /// The most turns a page holds, 1 to 1000 (default 100): the largest `limit` a request may ask
    /// for and the most a `since` read goes back.
    #[serde(default = "default_history_max_turns")]
    #[schemars(range(min = 1, max = 1000))]
    pub max_turns: u32,
    /// The most bytes of frames a page holds, as JSON, 64 KiB to 64 MiB (default 4 MiB): chains
    /// older than the newest that do not fit are left out.
    #[serde(default = "default_history_max_page_bytes")]
    #[schemars(range(min = 65_536, max = 67_108_864))]
    pub max_page_bytes: u64,
}

fn default_history_max_turns() -> u32 {
    100
}

fn default_history_max_page_bytes() -> u64 {
    4 * 1024 * 1024
}

impl Default for ServerHistory {
    fn default() -> Self {
        ServerHistory {
            max_turns: default_history_max_turns(),
            max_page_bytes: default_history_max_page_bytes(),
        }
    }
}

/// The origins that may call this API from a page of their own (`server.cors`, ADR 0047). The answer
/// allows the methods of the API, the request headers `Authorization`, `DPoP`, `Content-Type`,
/// `Accept`, `Last-Event-ID`, `X-Web-Revision`, `X-Client-Version` and `X-Vymalo-Device`, exposes `WWW-Authenticate`, `Date` and
/// `Content-Disposition`, and **never credentials**: a cross-origin caller sends a DPoP-bound token,
/// never a cookie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerCors {
    /// Each an origin compared exactly with the request's `Origin`: `scheme://host[:port]`, with no
    /// path, query, fragment, credentials or trailing slash, for example `tauri://localhost` or
    /// `http://tauri.localhost`. Never `*` or `null`. In production `http://` is refused, but for
    /// `localhost`, `127.0.0.1`, `[::1]` and a name under `.localhost` (Tauri's own on Windows and
    /// Android).
    #[schemars(length(min = 1))]
    pub allowed_origins: Vec<String>,
}

/// Where this process runs. `production` makes the configuration refuse what is only for a
/// single user on a local machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Environment {
    /// A local or shared development stack.
    #[default]
    Development,
    /// A deployment that serves real people.
    Production,
}

fn default_listen() -> String {
    DEFAULT_LISTEN.to_owned()
}

fn default_internal_listen() -> String {
    DEFAULT_INTERNAL_LISTEN.to_owned()
}

fn default_agent_listen() -> String {
    DEFAULT_AGENT_LISTEN.to_owned()
}

fn default_shutdown_grace_secs() -> u64 {
    15
}

impl Default for Server {
    fn default() -> Self {
        Server {
            listen: default_listen(),
            role: Role::default(),
            instance_id: None,
            surfaces: None,
            public_origin: None,
            public_url: None,
            shutdown_grace_secs: default_shutdown_grace_secs(),
            environment: Environment::default(),
            cors: None,
            min_client_version: None,
            base_path: None,
            history: ServerHistory::default(),
            internal: None,
            agent_listener: None,
        }
    }
}

/// The format of a log line: `json`, one object per line, what a log collector wants; or `text`,
/// human-readable lines for local development.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LogFormat {
    /// One JSON object per line: what a log collector wants.
    #[default]
    Json,
    /// Human-readable lines for local development.
    Text,
}

impl LogFormat {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            LogFormat::Json => "json",
            LogFormat::Text => "text",
        }
    }
}

/// Logging. The filter is `log.filter` (default `info,rmcp=off`: `rmcp=off`, the MCP library, is added to a
/// filter that does not name `rmcp`); `RUST_LOG` still wins while it is set, and is deprecated.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Log {
    /// The format of a log line (default `json`). Replaces `LOG_FORMAT`.
    #[serde(default)]
    pub format: LogFormat,
    /// The `tracing` filter of the process (default `info`): what `RUST_LOG` used to say, in the
    /// file. Its grammar is the `tracing_subscriber` one (`info`, `orch_app=debug,warn`), so a
    /// deployment that tuned `RUST_LOG` moves the same text here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
}

/// The Postgres database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Database {
    /// The connection string, a secret. Replaces `DATABASE_URL`.
    pub url: SecretRef,
    /// The connection string of the database itself, a secret, for what cannot go through a
    /// transaction-mode pooler (PgBouncer): the migrations at boot, the `LISTEN` connection of the
    /// wakeup, and the commands that open the database. Optional: without it everything uses `url`,
    /// as before. When it is set, `url` is the pooled endpoint of every other connection. It must not
    /// be the same text as `url`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_url: Option<SecretRef>,
    /// The pool size, at least 2 (default 10): the alias of `pool.maxConnections`, kept so that a
    /// file written before `pool` keeps working; the new name is preferred. Setting both to
    /// different numbers is an error. Replaces `DATABASE_MAX_CONNECTIONS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 2))]
    pub max_connections: Option<u64>,
    /// The pool on `url`: its size, the connections it keeps, how long a call waits and how long a
    /// connection lives. Every key is optional and the defaults are what the pool always did.
    #[serde(default, skip_serializing_if = "DatabasePool::is_empty")]
    pub pool: DatabasePool,
    /// How long one statement of a request may run, in milliseconds (default 30000; `0` is no
    /// limit). Applied to every transaction as a `SET LOCAL statement_timeout`, so a transaction
    /// that the planner or a lock makes misbehave gives its pooled connection back instead of
    /// holding it (a transaction-mode pooler is unaffected: the setting ends with the
    /// transaction). The `LISTEN` connection and the migrations are exempt. Replaces
    /// `DATABASE_STATEMENT_TIMEOUT_MS`.
    #[serde(default = "default_statement_timeout_ms")]
    pub statement_timeout_ms: u64,
}

/// The pool of `database.url` (ADR 0076, amended 2026-11-28). Deadpool has a size and the three
/// timeouts of a wait, a creation and a recycling; the minimum, the idle timeout and the lifetime
/// are kept by a task of the orchestrator (`orch-pg-connect`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasePool {
    /// The most connections the pool holds, at least 2 (default 10). The same setting as the alias
    /// `database.maxConnections`, whose name is older. Replaces `DATABASE_POOL_MAX_CONNECTIONS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 2))]
    pub max_connections: Option<u64>,
    /// Connections kept open when idle, from `0` (the default) to `maxConnections`: the pool opens
    /// them in the background and an idle timeout never closes below them. Replaces
    /// `DATABASE_POOL_MIN_CONNECTIONS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_connections: Option<u64>,
    /// How long a call waits for a connection, for the making of one and for the check of one it
    /// takes back, in milliseconds, at least 1 (default 30000). Replaces
    /// `DATABASE_POOL_ACQUIRE_TIMEOUT_MS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub acquire_timeout_ms: Option<u64>,
    /// An idle connection above `minConnections` is closed after this many milliseconds; `0` is
    /// never (the default). Replaces `DATABASE_POOL_IDLE_TIMEOUT_MS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_timeout_ms: Option<u64>,
    /// A connection is replaced once it is this many milliseconds old (when it is idle); `0` is
    /// never (the default). Replaces `DATABASE_POOL_MAX_LIFETIME_MS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lifetime_ms: Option<u64>,
}

impl DatabasePool {
    /// No key is set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// The pool's numbers with every default and the alias applied ([`Database::pool_values`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolValues {
    /// The most connections.
    pub max_connections: u64,
    /// Connections kept open when idle.
    pub min_connections: u64,
    /// The wait for a connection, in milliseconds.
    pub acquire_timeout_ms: u64,
    /// An idle connection above the minimum is closed after this; `0` is never.
    pub idle_timeout_ms: u64,
    /// A connection is replaced after this; `0` is never.
    pub max_lifetime_ms: u64,
}

impl Database {
    /// The size the file asks for: `pool.maxConnections`, else its alias `maxConnections`.
    #[must_use]
    pub fn effective_max_connections(&self) -> Option<u64> {
        self.pool.max_connections.or(self.max_connections)
    }

    /// The pool's numbers, the defaults applied.
    #[must_use]
    pub fn pool_values(&self) -> PoolValues {
        PoolValues {
            max_connections: self
                .effective_max_connections()
                .unwrap_or(DEFAULT_POOL_MAX_CONNECTIONS),
            min_connections: self.pool.min_connections.unwrap_or(0),
            acquire_timeout_ms: self
                .pool
                .acquire_timeout_ms
                .unwrap_or(DEFAULT_POOL_ACQUIRE_TIMEOUT_MS),
            idle_timeout_ms: self.pool.idle_timeout_ms.unwrap_or(0),
            max_lifetime_ms: self.pool.max_lifetime_ms.unwrap_or(0),
        }
    }
}

/// The default `database.pool.maxConnections`.
pub const DEFAULT_POOL_MAX_CONNECTIONS: u64 = 10;
/// The default `database.pool.acquireTimeoutMs`.
pub const DEFAULT_POOL_ACQUIRE_TIMEOUT_MS: u64 = 30_000;

fn default_statement_timeout_ms() -> u64 {
    30_000
}

/// The dispatcher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dispatcher {
    /// Outbox rows processed at once (default 32). Replaces `DISPATCHER_CONCURRENCY`.
    #[serde(default = "default_concurrency")]
    #[schemars(range(min = 1))]
    pub concurrency: u64,
    /// Seconds a crashed replica's claim blocks others, at least 3 (default 30). Also how long a
    /// local agent's run stays leased. Replaces `OUTBOX_LEASE_SECS`.
    #[serde(default = "default_lease_secs")]
    #[schemars(range(min = 3))]
    pub outbox_lease_secs: u64,
    /// Which due rows a claim takes first when more are waiting than there are free slots, `fair`
    /// or `fifo` (default `fair`, ADR 0066).
    /// `fifo` is the oldest-first order the dispatcher had before, kept as a switch to roll back to.
    #[serde(default)]
    pub order: DispatcherOrder,
}

/// The order the dispatcher claims due rows in (ADR 0066).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DispatcherOrder {
    /// The person with the fewest jobs running gets the next free slot; among equals, the oldest row.
    /// With one person, the same as `fifo`.
    #[default]
    Fair,
    /// The oldest row first, whoever it is for.
    Fifo,
}

impl DispatcherOrder {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            DispatcherOrder::Fair => "fair",
            DispatcherOrder::Fifo => "fifo",
        }
    }
}

fn default_concurrency() -> u64 {
    32
}

fn default_lease_secs() -> u64 {
    30
}

impl Default for Dispatcher {
    fn default() -> Self {
        Dispatcher {
            concurrency: default_concurrency(),
            outbox_lease_secs: default_lease_secs(),
            order: DispatcherOrder::default(),
        }
    }
}

/// The inbox worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Inbox {
    /// Seconds a worker's claim on a row lasts, at least 3 (default 30). Replaces
    /// `INBOX_LEASE_SECS`.
    #[serde(default = "default_lease_secs")]
    #[schemars(range(min = 3))]
    pub lease_secs: u64,
    /// Seconds between the worker's polls, at least 1 (default 2). Replaces `INBOX_POLL_SECS`.
    #[serde(default = "default_poll_secs")]
    #[schemars(range(min = 1))]
    pub poll_secs: u64,
    /// Seconds a report that matches no watch waits before it expires, at least 1 (default
    /// 86400). Replaces `INBOX_PARKED_TTL_SECS`.
    #[serde(default = "default_parked_ttl_secs")]
    #[schemars(range(min = 1))]
    pub parked_ttl_secs: u64,
    /// Claims of one row before it is given up on, at least 1 (default 10). Replaces
    /// `INBOX_MAX_ATTEMPTS`.
    #[serde(default = "default_inbox_max_attempts")]
    #[schemars(range(min = 1))]
    pub max_attempts: u64,
}

fn default_poll_secs() -> u64 {
    2
}

fn default_parked_ttl_secs() -> u64 {
    86_400
}

fn default_inbox_max_attempts() -> u64 {
    10
}

impl Default for Inbox {
    fn default() -> Self {
        Inbox {
            lease_secs: default_lease_secs(),
            poll_secs: default_poll_secs(),
            parked_ttl_secs: default_parked_ttl_secs(),
            max_attempts: default_inbox_max_attempts(),
        }
    }
}

/// The agents of this deployment.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agents {
    /// The agents file: a YAML list of `{id, name, transport?, cardUrl?, tokenEnv?, agent?,
    /// gate?}`, relative to this file's directory. Required unless `registry.url` is set.
    /// Replaces `AGENTS_FILE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub file: Option<String>,
    /// Runs of local agents stepped at once, at least 1 (default 4). A build without the Cargo
    /// feature `agent-local` refuses the key. Replaces `AGENT_LOCAL_CONCURRENCY`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub local_concurrency: Option<u64>,
    /// The platform's agent registry (`agent-registry/v1`, ADR 0022). A build without the Cargo
    /// feature `registry-platform` refuses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry: Option<Registry>,
}

/// The platform's agent registry, read live beside the agents file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Registry {
    /// The full URL of the document, `http` or `https`, with a host and no user name or
    /// password. Replaces `AGENT_REGISTRY_URL`.
    pub url: String,
    /// The bearer token sent to the registry, when it wants one. Replaces
    /// `AGENT_REGISTRY_TOKEN`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<SecretRef>,
    /// The bearer token sent to every agent the registry lists. Replaces
    /// `AGENT_REGISTRY_AGENT_TOKEN`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_token: Option<SecretRef>,
    /// Seconds one read may take, 1 to 60 (default 3). Replaces `AGENT_REGISTRY_TIMEOUT_SECS`.
    #[serde(default = "default_registry_timeout_secs")]
    #[schemars(range(min = 1, max = 60))]
    pub timeout_secs: u64,
    /// The most seconds a copy of the document is kept, 1 to 3600 (default 60). Replaces
    /// `AGENT_REGISTRY_MAX_AGE_SECS`.
    #[serde(default = "default_registry_max_age_secs")]
    #[schemars(range(min = 1, max = 3600))]
    pub max_age_secs: u64,
}

fn default_registry_timeout_secs() -> u64 {
    3
}

fn default_registry_max_age_secs() -> u64 {
    60
}

/// A source a job's work can be required to pass (ADR 0018). `ci`: CI reports the pushed commit
/// green (needs `gate.ci.required` and a CI webhook surface). `agent-checks`: the agent's own
/// `checks` artifact passes. `verifier`: another agent reviews the pushed commit (needs
/// `gate.verifier`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum GateSource {
    /// CI reports the pushed commit green. Needs `gate.ci.required` and a CI webhook surface.
    Ci,
    /// The agent's own `checks` artifact passes.
    AgentChecks,
    /// Another agent reviews the pushed commit. Needs `gate.verifier`.
    Verifier,
}

impl GateSource {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            GateSource::Ci => "ci",
            GateSource::AgentChecks => "agent-checks",
            GateSource::Verifier => "verifier",
        }
    }
}

/// The deployment's layer of the verification gate. The members have the names of an agent
/// entry's `gate` in the agents file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Gate {
    /// The sources every job's work must pass before it is done (default none: an agent that
    /// completes is done). Replaces `ORCH_GATE`.
    #[serde(default)]
    pub require: Vec<GateSource>,
    /// Attempts a job's agent gets under a gate, the first included, at least 1 and at most
    /// `maxAttemptsCap` (default 3, lowered to the cap when the cap is lower). Replaces
    /// `ORCH_MAX_ATTEMPTS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub max_attempts: Option<u64>,
    /// The most a target or a thread may raise the attempts to, 1 to 100 (default 10). Replaces
    /// `ORCH_MAX_ATTEMPTS_CAP`.
    #[serde(default = "default_max_attempts_cap")]
    #[schemars(range(min = 1, max = 100))]
    pub max_attempts_cap: u64,
    /// The agent that verifies the pushed work: the id of another configured agent. Needed when
    /// the gate requires `verifier`. Replaces `ORCH_VERIFIER`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub verifier: Option<String>,
    /// Seconds the verifier has to answer before the thread waits for the user, at least 1
    /// (default 1800). Replaces `ORCH_VERIFIER_TIMEOUT_SECS`.
    #[serde(default = "default_verifier_timeout_secs")]
    #[schemars(range(min = 1))]
    pub verifier_timeout_secs: u64,
    /// Seconds between a verification's looks at its thread, at least 1 (default 5). Replaces
    /// `ORCH_VERIFIER_WATCH_SECS`.
    #[serde(default = "default_verifier_watch_secs")]
    #[schemars(range(min = 1))]
    pub verifier_watch_secs: u64,
    /// The CI checks of the deployment's gate.
    #[serde(default)]
    pub ci: GateCi,
}

fn default_max_attempts_cap() -> u64 {
    10
}

fn default_verifier_timeout_secs() -> u64 {
    1800
}

fn default_verifier_watch_secs() -> u64 {
    5
}

impl Default for Gate {
    fn default() -> Self {
        Gate {
            require: Vec::new(),
            max_attempts: None,
            max_attempts_cap: default_max_attempts_cap(),
            verifier: None,
            verifier_timeout_secs: default_verifier_timeout_secs(),
            verifier_watch_secs: default_verifier_watch_secs(),
            ci: GateCi::default(),
        }
    }
}

/// The CI settings of the deployment's gate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GateCi {
    /// The names of the CI checks that must pass: GitHub's check name or workflow name, or the
    /// `name` of a generic report. A gate that requires `ci` must name at least one, here or in
    /// an agent's `gate.ci.required`. Replaces `ORCH_CI_REQUIRED`.
    #[serde(default)]
    pub required: Vec<String>,
    /// Seconds a job waits for the CI reports its gate needs before it is blocked, at least 1
    /// (default 3600). Replaces `ORCH_CI_TIMEOUT_SECS`.
    #[serde(default = "default_ci_timeout_secs")]
    #[schemars(range(min = 1))]
    pub timeout_secs: u64,
}

fn default_ci_timeout_secs() -> u64 {
    3600
}

impl Default for GateCi {
    fn default() -> Self {
        GateCi {
            required: Vec::new(),
            timeout_secs: default_ci_timeout_secs(),
        }
    }
}

/// What the chat surface takes in a message, beyond its words (ADR 0128).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chat {
    /// Whether a run may carry the typed parts of a message, `forwardedProps["vymalo.parts"]`: small
    /// JSON data and the ids of files the person uploaded (default `true`). While it is `false` a
    /// run that names a part is refused with `422 parts_unavailable` and nothing is written; a run
    /// that names none is unaffected, and an agent's input modes are listed whatever it says.
    #[serde(default = "default_true")]
    pub parts: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Chat { parts: true }
    }
}

/// Tool calls an agent holds for the person's yes (`approvals/v1`, ADR 0135).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approvals {
    /// Whether an A2A agent that lists `approvals/v1` may hold a tool call and ask in data (default
    /// `false`: such an agent asks in words). Set it to `true` only when every client people use
    /// draws the ask with its buttons: while a call is held, a message is refused with
    /// `409 approval_pending`, so a client without them can only stop the run.
    #[serde(default)]
    pub enabled: bool,
}

/// What a step records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Steps {
    /// Whether a step's input and output (what a tool was called with and what it returned) are
    /// recorded in the log, redacted and capped (ADR 0030; default `true`). Replaces
    /// `ORCH_STEPS_RECORD_IO`.
    #[serde(default = "default_true")]
    pub record_tool_io: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Steps {
    fn default() -> Self {
        Steps {
            record_tool_io: true,
        }
    }
}

/// The limits on asked agents (ADR 0026, `docs/api/thread-tools-v1.md` `ask_agent`): the owner's
/// decision 6 of plan 11 is the defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Asks {
    /// How deep a chain of asks may go, 1 to 4 (default 2): the addressed agent asks A (depth 1),
    /// A may ask B (depth 2), and B cannot ask. Replaces
    /// `ORCH_ASK_MAX_DEPTH`.
    #[serde(default = "default_ask_depth")]
    #[schemars(range(min = 1, max = 4))]
    pub max_depth: u64,
    /// How many asks one job may make, those that ended included, 1 to 64 (default 16). Replaces
    /// `ORCH_ASK_MAX_PER_JOB`.
    #[serde(default = "default_ask_per_job")]
    #[schemars(range(min = 1, max = 64))]
    pub max_per_job: u64,
    /// How many asks of a thread may run at once, 1 to 16 (default 4). Replaces
    /// `ORCH_ASK_MAX_RUNNING`.
    #[serde(default = "default_ask_running")]
    #[schemars(range(min = 1, max = 16))]
    pub max_running: u64,
    /// Seconds an ask may run before it ends `timed_out` and the asked agent is told to stop, 10
    /// to 7200 (default 1800). An agent may ask for less in a call, never for more. Replaces
    /// `ORCH_ASK_TIMEOUT_SECS`.
    #[serde(default = "default_ask_timeout_secs")]
    #[schemars(range(min = 10, max = 7200))]
    pub timeout_secs: u64,
}

fn default_ask_depth() -> u64 {
    2
}

fn default_ask_per_job() -> u64 {
    16
}

fn default_ask_running() -> u64 {
    4
}

fn default_ask_timeout_secs() -> u64 {
    1800
}

impl Default for Asks {
    fn default() -> Self {
        Asks {
            max_depth: default_ask_depth(),
            max_per_job: default_ask_per_job(),
            max_running: default_ask_running(),
            timeout_secs: default_ask_timeout_secs(),
        }
    }
}

/// What a team thread's hand-offs wait for (`teams`, ADR 0074, the owner's decision of 2026-12-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Teams {
    /// Seconds a hand-off waits for the person's answer before it expires and the floor goes back
    /// to them, 60 to 86400 (default 1800, thirty minutes).
    #[serde(default = "default_approval_expiry")]
    #[schemars(range(min = 60, max = 86_400))]
    pub approval_expiry: u32,
}

fn default_approval_expiry() -> u32 {
    1800
}

impl Default for Teams {
    fn default() -> Self {
        Teams {
            approval_expiry: default_approval_expiry(),
        }
    }
}

/// The default of `retention.threads.days`: ninety days.
pub const DEFAULT_THREAD_RETENTION_DAYS: u64 = 90;
/// The most `retention.threads.days` may be: a hundred years.
pub const MAX_THREAD_RETENTION_DAYS: u64 = 36_500;

/// The default age of every class of data `retention` names (ADR 0094, the owner's decision of
/// 2026-11-24): ninety days.
pub const DEFAULT_RETENTION_DAYS: u64 = 90;
/// The most an age of `retention` may be: a hundred years.
pub const MAX_RETENTION_DAYS: u64 = 36_500;
/// The default of `retention.sweepIntervalSecs` (ADR 0094, decision 3): ten minutes.
pub const DEFAULT_SWEEP_INTERVAL_SECS: u64 = 600;
/// The most `retention.sweepIntervalSecs` may be: a day.
pub const MAX_SWEEP_INTERVAL_SECS: u64 = 86_400;
/// The floor of `retention.inboxDays` while a webhook sender is enabled (ADR 0094, decision 5): the
/// built-in bound, in days, for the redelivery window of `webhook-github` and `webhook-generic`.
/// The window of GitHub is not verified yet, so the bound is a deliberately safe one.
pub const INBOX_REDELIVERY_FLOOR_DAYS: u64 = 7;
/// The floor of `retention.orphanFilesDays`: a presigned upload URL can live seven days, and an
/// object it writes is named by no artifact until the run that asked for it says so.
pub const ORPHAN_FILES_FLOOR_DAYS: u64 = 7;

/// How long a class of data is kept (ADR 0094): a number of days, 1 to 36500, or `forever`. `0` is
/// not a value, and an absent key is [`DEFAULT_RETENTION_DAYS`] days.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetentionAge {
    /// Kept this many days (1 to 36500).
    Days(u64),
    /// Never removed by age: the only way to keep a class for ever.
    Forever,
}

impl RetentionAge {
    /// The number of days, or `None` for `forever`.
    #[must_use]
    pub const fn days(self) -> Option<u64> {
        match self {
            RetentionAge::Days(days) => Some(days),
            RetentionAge::Forever => None,
        }
    }
}

impl Default for RetentionAge {
    fn default() -> Self {
        RetentionAge::Days(DEFAULT_RETENTION_DAYS)
    }
}

impl Serialize for RetentionAge {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            RetentionAge::Days(days) => serializer.serialize_u64(*days),
            RetentionAge::Forever => serializer.serialize_str("forever"),
        }
    }
}

impl<'de> Deserialize<'de> for RetentionAge {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Days(u64),
            Word(String),
        }
        // the schema pass has refused every other value; a message never quotes one
        match Raw::deserialize(deserializer)? {
            Raw::Days(days) if (1..=MAX_RETENTION_DAYS).contains(&days) => {
                Ok(RetentionAge::Days(days))
            }
            Raw::Word(word) if word == "forever" => Ok(RetentionAge::Forever),
            _ => Err(serde::de::Error::custom(
                "an age is 1 to 36500 days, or forever",
            )),
        }
    }
}

impl JsonSchema for RetentionAge {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "RetentionAge".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "How long a class is kept: a whole number of days, 1 to 36500, or `forever`. `0` is not a value. Absent: 90 days.",
            "oneOf": [
                { "type": "integer", "minimum": 1, "maximum": MAX_RETENTION_DAYS },
                { "const": "forever" }
            ]
        })
    }
}

/// Who ages the files of idle threads out (`retention.files`, ADR 0094, decision 2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RetentionFiles {
    /// The orchestrator's own age sweep, by `retention.filesDays`. The default.
    #[default]
    Orchestrator,
    /// The bucket's lifecycle rule. The orchestrator runs no age sweep for files (the orphan sweep
    /// still runs) and refuses to start when it cannot read an enabled rule on the bucket. Needs
    /// `artifacts.store: s3`; `retention.filesDays` is then not used.
    Bucket,
}

impl RetentionFiles {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            RetentionFiles::Orchestrator => "orchestrator",
            RetentionFiles::Bucket => "bucket",
        }
    }
}

/// What the orchestrator keeps and for how long (ADR 0094). Every age is a number of days or
/// `forever`; an absent key is 90 days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Retention {
    /// The threads of the people.
    #[serde(default)]
    pub threads: ThreadRetention,
    /// Finished runs of the local agents, with their journals (`orch_agent_runs`,
    /// `orch_agent_journal`), older than this.
    #[serde(default)]
    pub agent_journal_days: RetentionAge,
    /// Inbox rows `applied`, `expired` or `dead` older than this, and the watches that go with them.
    /// Below 7 days it is refused while `webhook-github` or `webhook-generic` is mounted: a late
    /// redelivery would look new.
    #[serde(default)]
    pub inbox_days: RetentionAge,
    /// Objects of the artifact store that no artifact names, older than this. Below 7 days it is
    /// refused: a presigned upload URL can live that long.
    #[serde(default)]
    pub orphan_files_days: RetentionAge,
    /// The files of a thread whose last activity is older than this.
    #[serde(default)]
    pub files_days: RetentionAge,
    /// Who removes the files of idle threads: `orchestrator` (the default, its age sweep by
    /// `filesDays`) or `bucket` (the bucket's lifecycle rule; startup is refused when the bucket
    /// has no enabled rule). The orphan sweep is always the orchestrator's.
    #[serde(default)]
    pub files: RetentionFiles,
    /// Seconds a sweep sleeps between two passes, 1 to 86400 (default 600).
    #[serde(default = "default_sweep_interval_secs")]
    #[schemars(range(min = 1, max = 86400))]
    pub sweep_interval_secs: u64,
}

fn default_sweep_interval_secs() -> u64 {
    DEFAULT_SWEEP_INTERVAL_SECS
}

impl Default for Retention {
    fn default() -> Self {
        Retention {
            threads: ThreadRetention::default(),
            agent_journal_days: RetentionAge::default(),
            inbox_days: RetentionAge::default(),
            orphan_files_days: RetentionAge::default(),
            files_days: RetentionAge::default(),
            files: RetentionFiles::default(),
            sweep_interval_secs: DEFAULT_SWEEP_INTERVAL_SECS,
        }
    }
}

/// The retention of threads: a thread with no active job whose last event is older than `days` is
/// erased by the sweep, through the same path as the person's own delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThreadRetention {
    /// How many days a thread is kept after its last event, 1 to 36500 (default 90).
    #[serde(default = "default_thread_retention_days")]
    #[schemars(range(min = 1, max = 36500))]
    pub days: u64,
}

fn default_thread_retention_days() -> u64 {
    DEFAULT_THREAD_RETENTION_DAYS
}

impl Default for ThreadRetention {
    fn default() -> Self {
        ThreadRetention {
            days: DEFAULT_THREAD_RETENTION_DAYS,
        }
    }
}

/// The default of `usage.retentionMonths`.
pub const DEFAULT_USAGE_RETENTION_MONTHS: u64 = 24;
/// The most `usage.retentionMonths` may be: a hundred years.
pub const MAX_USAGE_RETENTION_MONTHS: u64 = 1200;
/// The most entries `usage.prices.models` may have.
pub const MAX_USAGE_PRICED_MODELS: usize = 256;

/// The usage ledger of the people (ADR 0065): a record, per person and UTC month, of the tokens
/// their threads used and the time their commands used in a sandbox, kept in counts. The prices
/// are applied when the month is read, so changing them re-prices every month.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Usage {
    /// How many UTC calendar months of the ledger are kept, 1 to 1200 (default 24). The current
    /// month is one of them: 24 keeps this month and the 23 before it. A sweep removes the older
    /// months, 1000 tasks at a time, every hour, in every process that runs workers.
    #[serde(default = "default_usage_retention_months")]
    #[schemars(range(min = 1, max = 1200))]
    pub retention_months: u64,
    /// The prices `GET /api/me/usage` puts on a month. Absent: nothing is priced, every line of
    /// the answer says so, and its total is incomplete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prices: Option<UsagePrices>,
}

fn default_usage_retention_months() -> u64 {
    DEFAULT_USAGE_RETENTION_MONTHS
}

impl Default for Usage {
    fn default() -> Self {
        Usage {
            retention_months: DEFAULT_USAGE_RETENTION_MONTHS,
            prices: None,
        }
    }
}

/// The prices of a deployment: one currency, a price per million tokens for each model, and
/// optionally a price for the sandbox. **Every price is a decimal string**, never a YAML number
/// (a float cannot hold `0.1`): digits, then optionally a point and one to six more digits, at
/// most `1000000`, such as `"0.40"`. It is read exactly, into millionths of the currency unit.
/// A model or a sandbox with no price is said so in the answer and is never counted as free.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsagePrices {
    /// The currency of every price and of the totals: exactly three upper-case ASCII letters, such
    /// as `EUR` (the shape of an ISO 4217 code; whether it names a currency is not checked).
    pub currency: String,
    /// The models that have a price, at most 256. A usage line matches the entry with the same
    /// `provider` (an absent provider matches a line that reports none) and the same `model`,
    /// exactly (no case folding, no prefix). Two entries for one provider and model are refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 256))]
    pub models: Vec<UsageModelPrice>,
    /// The price of the time commands used in a sandbox. Absent: sandbox lines are unpriced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<UsageSandboxPrice>,
}

/// The price of one model, per million tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageModelPrice {
    /// The provider as the agent reports it (such as `openai`). Absent: the entry matches the
    /// lines that report no provider, and only those. At most 128 bytes, no control character.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// The model as the agent reports it. At most 128 bytes, no control character.
    pub model: String,
    /// The price of a million input tokens that were not read from a cache. Tokens written to a
    /// cache are input tokens and are priced here. A decimal string such as `"0.40"`.
    pub input: String,
    /// The price of a million input tokens read from a provider's cache. A model with no
    /// discount says its `input` again. A decimal string such as `"0.10"`.
    pub cached_input: String,
    /// The price of a million output tokens. Reasoning tokens are output tokens and are priced
    /// here. A decimal string such as `"1.60"`.
    pub output: String,
}

/// The price of the time commands used in a sandbox, from the CPU and the memory its pods asked
/// for (the requests, not what was used). A sandbox whose pod asked for neither is unpriced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageSandboxPrice {
    /// The price of one CPU core for one hour. A decimal string such as `"0.04"`.
    pub cpu_core_hour: String,
    /// The price of one GiB of memory for one hour. A decimal string such as `"0.005"`.
    pub gib_hour: String,
}

/// The audience the deployment's identity provider is known by, unless `leaf.issuerAudience` says another.
pub const DEFAULT_LEAF_AUDIENCE: &str = "another-idp";

/// The file the kubelet projects the service-account token to, unless `leaf.tokenPath` says another.
pub const DEFAULT_LEAF_TOKEN_PATH: &str = "/var/run/secrets/another/issuer/token";

/// The orchestrator's own signing leaf (ADR 0126, adam-rs ADR 0110): a certificate of kind `orchestrator` for a key
/// that is made in memory at start and never written. With a source, `/readyz` is 503 until the first leaf arrives
/// and after the last one ended, and the utility model calls and the calls to the agents of the deployment are signed
/// with it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Leaf {
    /// Where the leaf comes from (default `none`).
    #[serde(default)]
    pub source: LeafSourceKind,
    /// `issuer`, required: the identity provider's in-cluster address, an absolute `http` or `https` URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_url: Option<String>,
    /// `issuer`: the identity provider's name, the audience of the projected token (default `another-idp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_audience: Option<String>,
    /// `issuer`: the file the kubelet projects the token to, read at every request because the kubelet rotates it
    /// (default `/var/run/secrets/another/issuer/token`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_path: Option<String>,
    /// `files`, required: a PEM certificate chain, the leaf first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_file: Option<String>,
    /// `files`, required: the leaf's PKCS#8 private key, PEM. For tests and operators with their own tooling: the
    /// `issuer` source never writes a key anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_file: Option<String>,
}

/// Where the orchestrator's leaf comes from (`leaf.source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeafSourceKind {
    /// No leaf: nothing is signed, and readiness depends on none. A local run.
    #[default]
    None,
    /// The deployment's identity provider issues it, for a certificate request and the pod's projected
    /// service-account token.
    Issuer,
    /// A chain and a key read from files.
    Files,
}

impl LeafSourceKind {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Issuer => "issuer",
            Self::Files => "files",
        }
    }
}

/// The model endpoints.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Models {
    /// Endpoints by name (a slug: `a-z`, `0-9` and `-`, up to 32 characters). The legacy
    /// `ORCH_MODEL_*` variables are the endpoint named `default`.
    #[serde(default)]
    pub endpoints: BTreeMap<String, Endpoint>,
}

/// An OpenAI-compatible Responses endpoint (ADR 0005, ADR 0123, ADR 0126). It has no key and no
/// bearer: a call carries the person's signed prompt, and the orchestrator signs it in process with
/// its own leaf (`leaf`). The base URL is the model gateway, never a signing proxy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Endpoint {
    /// The base URL, up to and not including `/responses`, `http` or `https`: written here, or
    /// read from `{ env: NAME }` or `{ file: PATH }` when it is kept in a secret store. Replaces
    /// `ORCH_MODEL_BASE_URL`.
    pub base_url: UrlRef,
    /// Seconds one question may take, at least 1 (default 20). Replaces
    /// `ORCH_MODEL_TIMEOUT_SECS`.
    #[serde(default = "default_model_timeout_secs")]
    #[schemars(range(min = 1))]
    pub timeout_secs: u64,
    /// The reasoning effort every call to this endpoint asks for, sent as `reasoning.effort` of
    /// the Responses call. Absent (the default): the call names none and the model's own default
    /// applies. `none` is for a model that thinks unless told not to: a task has a few dozen
    /// tokens to answer in (a title gets 32), which a model that thinks spends before it writes
    /// a word. An endpoint whose model does not take the level refuses the call, so name it only
    /// for a model that does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
}

fn default_model_timeout_secs() -> u64 {
    20
}

/// A value of the Responses API's `reasoning.effort`, as the model gateway lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    /// The model does not think.
    None,
    /// The least thinking that is not none.
    Minimal,
    /// Low.
    Low,
    /// Medium.
    Medium,
    /// High.
    High,
    /// Higher than high.
    Xhigh,
    /// The most.
    Max,
}

impl ReasoningEffort {
    /// The word on the wire, as the file writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// The utility tasks: what the orchestrator asks a model for on its own account, each with the
/// endpoint, model, prompt and language rule it runs with (ADR 0035). A task that is absent is
/// off.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tasks {
    /// The thread title. Absent: titles are off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<TitleTask>,
    /// The thread description. Absent: threads have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<DescriptionTask>,
    /// The suggestions offered under a job's finished answer. Absent: none are offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestions: Option<SuggestionsTask>,
    /// The voice note task: when a person sends a message that carries a voice note (an Ogg Opus
    /// or Vorbis file, `audio/ogg`), the orchestrator decodes it to WAV, asks the model gateway's
    /// transcription for the words and tells the agent them, marked as the person's dictated
    /// words, beside the file, which stays attached. **On by default**, and each call is billed: it
    /// runs for the endpoint `default` with the model `whisper-1` when this key is absent. A
    /// failure to transcribe never fails the run: the agent gets the file alone, with a note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcription: Option<TranscriptionTask>,
}

/// The voice note task (see [`Tasks::transcription`]). Every key has a default, so `transcription: {}`
/// is the task as it is when the key is absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptionTask {
    /// The switch: `false` sends a voice note to the agent as the file alone, and no call is made
    /// or billed (default `true`).
    #[serde(default = "default_transcription_enabled")]
    pub enabled: bool,
    /// The name of an endpoint in `models.endpoints` whose gateway has `POST
    /// {baseUrl}/audio/transcriptions` (default `default`). The call's own `timeoutSecs`, not the
    /// endpoint's, bounds it.
    #[serde(default = "default_transcription_endpoint")]
    #[schemars(length(min = 1))]
    pub endpoint: String,
    /// The speech model's name at the endpoint (default `whisper-1`).
    #[serde(default = "default_transcription_model")]
    #[schemars(length(min = 1))]
    pub model: String,
    /// The largest voice note that is transcribed, in bytes, 1 to 10485760 (10 MiB, the largest
    /// file the app sends; default 10485760). A larger one is sent as the file alone.
    #[serde(default = "default_transcription_max_bytes")]
    #[schemars(range(min = 1, max = 10_485_760))]
    pub max_bytes: u64,
    /// The longest voice note that is transcribed, in seconds, 1 to 600 (default 120). A longer one is
    /// sent as the file alone; the check is made while it is decoded.
    #[serde(default = "default_transcription_max_seconds")]
    #[schemars(range(min = 1, max = 600))]
    pub max_seconds: u32,
    /// Seconds the call may take, upload included, 1 to 600 (default 90). It is the call's own bound,
    /// apart from the endpoint's `timeoutSecs`, which a chat call keeps: a long note takes longer
    /// than a title.
    #[serde(default = "default_transcription_timeout_secs")]
    #[schemars(range(min = 1, max = 600))]
    pub timeout_secs: u64,
}

fn default_transcription_timeout_secs() -> u64 {
    90
}

fn default_transcription_enabled() -> bool {
    true
}

fn default_transcription_endpoint() -> String {
    "default".to_owned()
}

fn default_transcription_model() -> String {
    "whisper-1".to_owned()
}

fn default_transcription_max_bytes() -> u64 {
    10 * 1024 * 1024
}

fn default_transcription_max_seconds() -> u32 {
    120
}

impl Default for TranscriptionTask {
    fn default() -> Self {
        TranscriptionTask {
            enabled: default_transcription_enabled(),
            endpoint: default_transcription_endpoint(),
            model: default_transcription_model(),
            max_bytes: default_transcription_max_bytes(),
            max_seconds: default_transcription_max_seconds(),
            timeout_secs: default_transcription_timeout_secs(),
        }
    }
}

/// The title task: after the agent's first reply, the model is asked for a 3 to 6 word title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TitleTask {
    /// The name of an endpoint in `models.endpoints`.
    #[schemars(length(min = 1))]
    pub endpoint: String,
    /// The model's name at the endpoint. Replaces `ORCH_TITLE_MODEL`.
    #[schemars(length(min = 1))]
    pub model: String,
    /// The guidance that says what to write and in what style, in place of the core's own; read
    /// once at startup. The core always adds the form of the answer, the data clause, the fence
    /// around the conversation and the language line, last, whatever this says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Prompt>,
    /// Most tokens of answer, 1 to 256 (default 32).
    #[serde(default = "default_title_max_tokens")]
    #[schemars(range(min = 1, max = 256))]
    pub max_tokens: u32,
    /// The language of the title: the person's (`conversation`, the default) or a fixed one.
    #[serde(default)]
    pub language: Language,
}

fn default_title_max_tokens() -> u32 {
    32
}

/// The description task: when a job ends or pauses for the person, the model is asked for a
/// sentence or two on what the thread is about now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DescriptionTask {
    /// The name of an endpoint in `models.endpoints`.
    #[schemars(length(min = 1))]
    pub endpoint: String,
    /// The model's name at the endpoint.
    #[schemars(length(min = 1))]
    pub model: String,
    /// The guidance that says what to write and in what style, in place of the core's own; read
    /// once at startup. The core always adds the form of the answer, the data clause, the fence
    /// around the conversation and the language line, last, whatever this says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Prompt>,
    /// Most tokens of answer, 1 to 1024 (default 160).
    #[serde(default = "default_description_max_tokens")]
    #[schemars(range(min = 1, max = 1024))]
    pub max_tokens: u32,
    /// The language of the description: the person's (`conversation`, the default) or a fixed one.
    #[serde(default)]
    pub language: Language,
    /// Where a description is cut, at a word: 40 to 500 characters (default 300).
    #[serde(default = "default_description_max_chars")]
    #[schemars(range(min = 40, max = 500))]
    pub max_chars: u32,
    /// When a new description is asked for.
    #[serde(default)]
    pub recompute: Recompute,
}

fn default_description_max_tokens() -> u32 {
    160
}

fn default_description_max_chars() -> u32 {
    300
}

/// When a new description is asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recompute {
    /// How many messages (of the person, and the agent's final words) the conversation has to have
    /// grown by since the last description before a new one is asked for, at least 1 (default 4).
    /// Fewer is no model call.
    #[serde(default = "default_min_new_messages")]
    #[schemars(range(min = 1))]
    pub min_new_messages: u32,
}

fn default_min_new_messages() -> u32 {
    4
}

/// The suggestions task: after a job's final answer, the model is asked for at most three short
/// next things the person could say (ADR 0035, amended 2026-11-28).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SuggestionsTask {
    /// The name of an endpoint in `models.endpoints`.
    #[schemars(length(min = 1))]
    pub endpoint: String,
    /// The model's name at the endpoint.
    #[schemars(length(min = 1))]
    pub model: String,
    /// The guidance that says what to write and in what style, in place of the core's own; read
    /// once at startup. The core always adds the form of the answer (at most three suggestions,
    /// one per line, at most 80 characters each), the data clause, the fence around the
    /// conversation and the language line, last, whatever this says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Prompt>,
    /// Most tokens of answer, 1 to 512 (default 200).
    #[serde(default = "default_suggestions_max_tokens")]
    #[schemars(range(min = 1, max = 512))]
    pub max_tokens: u32,
    /// The language of the suggestions: the person's (`conversation`, the default) or a fixed one.
    #[serde(default)]
    pub language: Language,
}

fn default_suggestions_max_tokens() -> u32 {
    200
}

impl Default for Recompute {
    fn default() -> Self {
        Recompute {
            min_new_messages: default_min_new_messages(),
        }
    }
}

/// A prompt, given inline or by file: `{ inline: TEXT }` or `{ file: PATH }` (a relative path is
/// relative to the directory of the configuration file). UTF-8, 1 to 4096 bytes once the space
/// around it is cut. A file is read once, at startup.
#[derive(Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Prompt {
    /// The text itself.
    Inline(String),
    /// The path of a file that holds the text.
    File(String),
}

impl Serialize for Prompt {
    /// As the one-entry mapping it is written as in the file, `{ inline: TEXT }` or
    /// `{ file: PATH }`, in JSON and in YAML alike (the derived form would be a YAML tag, which the
    /// loader refuses).
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap as _;
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Prompt::Inline(text) => map.serialize_entry("inline", text)?,
            Prompt::File(path) => map.serialize_entry("file", path)?,
        }
        map.end()
    }
}

impl std::fmt::Debug for Prompt {
    /// The reference is printed as written in the file; the text of an inline prompt is not a
    /// secret, but it is long, so it is cut.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Prompt::Inline(text) => write!(f, "{{ inline: {} bytes }}", text.len()),
            Prompt::File(path) => write!(f, "{{ file: {path} }}"),
        }
    }
}

/// The language a task writes in: `conversation` is the language the person writes in, found in
/// their messages and checked on the answer; any other is fixed, named in the request and checked
/// against its own script. The set is the core's, closed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// The language of the person's messages.
    #[default]
    Conversation,
    /// English.
    English,
    /// French.
    French,
    /// German.
    German,
    /// Spanish.
    Spanish,
    /// Portuguese.
    Portuguese,
    /// Italian.
    Italian,
    /// Chinese.
    Chinese,
    /// Japanese.
    Japanese,
    /// Korean.
    Korean,
    /// A language written in Cyrillic.
    Cyrillic,
    /// A language written in Arabic script.
    Arabic,
    /// Hebrew.
    Hebrew,
    /// Greek.
    Greek,
    /// A language written in Devanagari.
    Devanagari,
    /// Thai.
    Thai,
}

impl Language {
    /// The name used in the file, which is the name `orch_core` reads
    /// (`LanguageRule::from_config_name`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Language::Conversation => "conversation",
            Language::English => "english",
            Language::French => "french",
            Language::German => "german",
            Language::Spanish => "spanish",
            Language::Portuguese => "portuguese",
            Language::Italian => "italian",
            Language::Chinese => "chinese",
            Language::Japanese => "japanese",
            Language::Korean => "korean",
            Language::Cyrillic => "cyrillic",
            Language::Arabic => "arabic",
            Language::Hebrew => "hebrew",
            Language::Greek => "greek",
            Language::Devanagari => "devanagari",
            Language::Thai => "thai",
        }
    }
}

/// What the web is told about how to show things: the one part of the file it can read, served as
/// `GET /api/config` (ADR 0034). **It has no secret and never will**: a test asserts that its
/// schema holds no secret reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ui {
    /// Whether the web shows a thread's description (default true). The API returns it either
    /// way.
    #[serde(default = "default_true")]
    pub show_descriptions: bool,
    /// How the web opens a long thread (ADR 0059). `GET /api/config` serves it only when the
    /// process mounts the AG-UI surface, which is where the history route is, so its presence is
    /// the capability.
    #[serde(default)]
    pub history: UiHistory,
    /// The interface languages this deployment offers (ADR 0085): the web draws a picker from them
    /// and sends the person's choice with each message. Each is a language tag an interface offers —
    /// a language, an optional script of four letters and an optional region of two letters or three
    /// digits — and the list is the four of the design when the file names none. The schema refuses
    /// an empty list and more than 32 entries; the rules pass refuses an entry that is not such a tag
    /// and two entries that are the same tag case-insensitively.
    #[serde(default = "default_languages")]
    #[schemars(length(min = 1, max = 32), default = "default_languages")]
    pub languages: Vec<String>,
}

/// The languages an interface offers from day 0 (ADR 0085): British English, French, Swiss
/// German and Friulian.
pub const DEFAULT_LANGUAGES: [&str; 4] = ["en-GB", "fr-FR", "gsw-CH", "fur-IT"];

/// The most `ui.languages` may list, 32: a picker, not a directory. The schema attribute on
/// [`Ui::languages`] carries the same number as a literal.
pub const MAX_UI_LANGUAGES: usize = 32;

fn default_languages() -> Vec<String> {
    DEFAULT_LANGUAGES
        .iter()
        .map(|tag| (*tag).to_owned())
        .collect()
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            show_descriptions: true,
            history: UiHistory::default(),
            languages: default_languages(),
        }
    }
}

/// `ui.history`: what the web asks for when it opens a thread at its end (ADR 0059). Both counts
/// are at most `server.history.maxTurns`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiHistory {
    /// The turns the web asks for when it opens a thread, 1 to 100 (default 12).
    #[serde(default = "default_initial_turns")]
    #[schemars(range(min = 1, max = 100))]
    pub initial_turns: u32,
    /// The turns of the first older page the web asks for on scrolling up, 1 to 100 (default 20);
    /// each later page asks for more, up to `server.history.maxTurns`.
    #[serde(default = "default_page_turns")]
    #[schemars(range(min = 1, max = 100))]
    pub page_turns: u32,
    /// Whether the web opens a thread from its history (default true): the newest turns first, the
    /// older ones as the person scrolls up. `false` opens it as it always did, by replaying the
    /// whole log.
    #[serde(default = "default_windowed")]
    pub windowed: bool,
}

fn default_windowed() -> bool {
    true
}

fn default_initial_turns() -> u32 {
    12
}

fn default_page_turns() -> u32 {
    20
}

impl Default for UiHistory {
    fn default() -> Self {
        UiHistory {
            initial_turns: default_initial_turns(),
            page_turns: default_page_turns(),
            windowed: default_windowed(),
        }
    }
}

/// The most `artifacts.maxFileBytes` may be, 256 MiB: a file is written whole (it is held in memory
/// once), so the cap is a memory bound as much as a policy.
pub const MAX_FILE_BYTES_LIMIT: u64 = 256 * 1024 * 1024;

/// The default of `artifacts.maxFileBytes`, 10 MiB.
pub const DEFAULT_MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// The most `artifacts.maxPerJobBytes` may be, 4 GiB.
pub const MAX_PER_JOB_BYTES_LIMIT: u64 = 4 * 1024 * 1024 * 1024;

/// The default of `artifacts.maxPerJobBytes`, 100 MiB.
pub const DEFAULT_MAX_PER_JOB_BYTES: u64 = 100 * 1024 * 1024;

/// The default of `artifacts.s3.region`.
pub const DEFAULT_S3_REGION: &str = "us-east-1";

/// The most `artifacts.upload.maxBytes` may be, 5 GiB: what one S3 `PUT` takes. A multipart upload
/// is not built (ADR 0058).
pub const MAX_UPLOAD_BYTES_LIMIT: u64 = 5 * 1024 * 1024 * 1024;

/// The default of `artifacts.upload.ttlSecs`, five minutes: how long a presigned URL lives.
pub const DEFAULT_UPLOAD_TTL_SECS: u64 = 300;

/// The shortest `artifacts.upload.ttlSecs`.
pub const MIN_UPLOAD_TTL_SECS: u64 = 30;

/// The longest `artifacts.upload.ttlSecs`, an hour.
pub const MAX_UPLOAD_TTL_SECS: u64 = 3600;

/// The default of `artifacts.s3.presignTtlSecs`, five minutes: how long the URL a download is
/// redirected to works (the two shared routes use at most a minute of it).
pub const DEFAULT_PRESIGN_TTL_SECS: u64 = 300;

/// The shortest `artifacts.s3.presignTtlSecs`.
pub const MIN_PRESIGN_TTL_SECS: u64 = 30;

/// The longest `artifacts.s3.presignTtlSecs`, an hour.
pub const MAX_PRESIGN_TTL_SECS: u64 = 3600;

/// Which store keeps the files, one of the implementations of the `ArtifactStore` port. A build
/// that does not have the Cargo feature of the one named refuses it (exit 78), never ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactStoreKind {
    /// A directory (`artifacts.fs.root`), for development and a single node. Needs the Cargo
    /// feature `artifacts-fs`. Every role of the deployment must see the same directory.
    Fs,
    /// An S3 bucket (`artifacts.s3`), AWS or any S3-compatible server. Needs the Cargo feature
    /// `artifacts-s3`.
    S3,
}

impl ArtifactStoreKind {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            ArtifactStoreKind::Fs => "fs",
            ArtifactStoreKind::S3 => "s3",
        }
    }

    /// The Cargo feature of the `orchestrator` package that compiles the store in.
    pub const fn feature(self) -> &'static str {
        match self {
            ArtifactStoreKind::Fs => "artifacts-fs",
            ArtifactStoreKind::S3 => "artifacts-s3",
        }
    }
}

/// The artifact store (ADR 0032): the files an agent hands over, kept by the hash of their
/// content. The event log keeps only the reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Artifacts {
    /// Which store: `fs` (a directory, for development and one node) or `s3` (a bucket). The
    /// section of the store chosen is required, and the other one is an error.
    pub store: ArtifactStoreKind,
    /// The directory store. Required with `store: fs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fs: Option<ArtifactsFs>,
    /// The S3 store. Required with `store: s3`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s3: Option<ArtifactsS3>,
    /// The largest file kept, in bytes: 1 to 268435456 (256 MiB), default 10485760 (10 MiB). A
    /// larger file is not kept: the agent's artifact is shown without it, with an error.
    #[serde(default = "default_max_file_bytes")]
    #[schemars(range(min = 1, max = 268_435_456))]
    pub max_file_bytes: u64,
    /// The most bytes of files one job keeps (a job is one run of an agent): 1 to 4294967296
    /// (4 GiB), default 104857600 (100 MiB). A job also keeps at most 50 files. A file that would go
    /// over either is not kept, like one over `maxFileBytes`.
    #[serde(default = "default_max_per_job_bytes")]
    #[schemars(range(min = 1, max = 4_294_967_296u64))]
    pub max_per_job_bytes: u64,
    /// The hosts a `url` part of an agent's artifact may be fetched from (`files.example.com`,
    /// `10.0.0.5:8080`: a host name or address, with or without a port, no scheme, path, wildcard
    /// or credentials). Default none: a `url` part stays a link. A host here is **trusted**: the
    /// orchestrator reads a file from it on an agent's say-so, over `http` or `https`, with no
    /// redirect followed, no credential sent, within `maxFileBytes`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fetch_hosts: Vec<String>,
    /// Large files by a presigned upload (`uploads/v1`, ADR 0058). Absent: the extension is off
    /// and `raw` is the only way a file reaches a thread. Present: needs `store: s3` with
    /// `s3.publicEndpoint`, `threadTools` and the `thread-tools` surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upload: Option<ArtifactsUpload>,
}

/// Large files by a presigned upload (`uploads/v1`, ADR 0058): an agent whose card lists the
/// extension asks the thread tools for a slot, sends the bytes straight to the bucket, and names
/// the upload in its artifact. The limits of the files a job keeps (`artifacts.maxPerJobBytes` and
/// 50 files) count uploaded files too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsUpload {
    /// The most bytes one uploaded file may be: 1 to 5368709120 (5 GiB, what one S3 `PUT` takes),
    /// and not more than `artifacts.maxPerJobBytes` (a larger file could never be kept), so the
    /// most in practice is 4 GiB, the ceiling of `maxPerJobBytes` itself. Told to the agent in the
    /// message, and checked again when it asks for a slot and when it names the upload.
    #[schemars(range(min = 1, max = 5_368_709_120u64))]
    pub max_bytes: u64,
    /// Seconds a slot's URL works: 30 to 3600 (default 300). Told to the agent in the message.
    #[serde(default = "default_upload_ttl_secs")]
    #[schemars(range(min = 30, max = 3600))]
    pub ttl_secs: u64,
}

fn default_upload_ttl_secs() -> u64 {
    DEFAULT_UPLOAD_TTL_SECS
}

fn default_max_file_bytes() -> u64 {
    DEFAULT_MAX_FILE_BYTES
}

fn default_max_per_job_bytes() -> u64 {
    DEFAULT_MAX_PER_JOB_BYTES
}

/// The directory store.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsFs {
    /// The directory the files are kept in; relative to this file's directory. It is made (mode
    /// 0700) when it is not there. The worker that keeps a file and the control plane that serves
    /// it must see the same directory: one machine, or a shared volume.
    #[schemars(length(min = 1))]
    pub root: String,
}

/// The S3 store. The bucket is addressed in the path of the endpoint when there is one, and as a
/// host name of AWS otherwise. The credentials are static: this build does not read `AWS_*`
/// variables or an instance profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsS3 {
    /// The bucket, which must exist: 3 to 63 characters, lower case letters, digits, `-` and `.`,
    /// starting and ending with a letter or a digit.
    pub bucket: String,
    /// The region (default `us-east-1`, which S3-compatible servers that have none expect).
    #[serde(default = "default_s3_region")]
    #[schemars(length(min = 1, max = 32))]
    pub region: String,
    /// The server's URL, `http` or `https`, for a server other than AWS (`https://minio.example.com`).
    /// Absent: AWS S3 in `region`. An `http` endpoint sends the files in the clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// The URL agents reach the bucket at, when it is not `endpoint` (ADR 0058, A2): `https://`, with a
    /// host and no credentials, query or fragment (`http://` only outside `server.environment:
    /// production`). **The host of every presigned URL**: SigV4 signs the `Host`, so a URL for the
    /// Service the orchestrator reaches the bucket at does not work at the public name. The store
    /// signs for it and never calls it. Absent: nothing is presigned, and `artifacts.upload` is an
    /// error. The bucket is addressed in the path, as for `endpoint`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_endpoint: Option<String>,
    /// How a file is sent to the person who reads it (ADR 0058, A1): `stream` (the default) sends
    /// the bytes through the orchestrator, as for the directory store; `redirect` answers the
    /// download routes with a `302` to a presigned `GET` on `publicEndpoint`, so a large file does
    /// not cross the orchestrator. **Opt-in, and the browser must be allowed to follow it**: the
    /// web fetches a file with `fetch` and its `connect-src` does not list the files host, so
    /// `redirect` turned on for the stock web breaks every file in it. Needs `publicEndpoint`.
    #[serde(default)]
    pub downloads: ArtifactDownloads,
    /// Seconds the URL of a redirected download works: 30 to 3600 (default 300). The two shared
    /// routes (`/api/shared`, `/api/public/shared`) use at most 60 of them, so a revoked link
    /// stops serving within a minute. Used by `downloads: redirect`, and checked whatever
    /// `downloads` is: a value out of range is refused even when files are streamed.
    #[serde(default = "default_presign_ttl_secs")]
    #[schemars(range(min = 30, max = 3600))]
    pub presign_ttl_secs: u64,
    /// A prefix every key is put under (`orchestrator/prod`: `a-z`, `A-Z`, `0-9`, `.`, `_`, `-`
    /// and `/`, no `..`, at most 128 characters), so one bucket serves several deployments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 128))]
    pub prefix: Option<String>,
    /// The access key id, a secret.
    pub access_key_id: SecretRef,
    /// The secret access key, a secret.
    pub secret_access_key: SecretRef,
    /// Seconds one request may take, 1 to 3600 (default 60).
    #[serde(default = "default_s3_timeout_secs")]
    #[schemars(range(min = 1, max = 3600))]
    pub timeout_secs: u64,
}

/// How the download routes send a file of an S3 store (`artifacts.s3.downloads`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactDownloads {
    /// The bytes go through the orchestrator, streamed from the store.
    #[default]
    Stream,
    /// A `302` to a presigned `GET` on `artifacts.s3.publicEndpoint`.
    Redirect,
}

/// The most keys `secrets.pg.keys` may list: two during a rotation, a few left over from earlier ones.
pub const MAX_USER_SECRET_KEYS: usize = 16;

/// Which store keeps a person's secrets, one of the implementations of the `SecretStore` port. A
/// build that does not have the Cargo feature of the one named refuses it (exit 78), never ignores
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SecretStoreKind {
    /// A table of the orchestrator's own Postgres (`secrets.pg`), each secret sealed with
    /// AES-256-GCM under a key of this file. Needs the Cargo feature `secrets-pg`.
    Pg,
    /// A KV v2 mount of a self-hosted OpenBao or Vault (`secrets.openbao`), which seals what it
    /// keeps. Needs the Cargo feature `secrets-openbao`.
    Openbao,
}

impl SecretStoreKind {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            SecretStoreKind::Pg => "pg",
            SecretStoreKind::Openbao => "openbao",
        }
    }

    /// The Cargo feature of the `orchestrator` package that compiles the store in.
    pub const fn feature(self) -> &'static str {
        match self {
            SecretStoreKind::Pg => "secrets-pg",
            SecretStoreKind::Openbao => "secrets-openbao",
        }
    }
}

/// The store of a person's own credentials (ADR 0046): the tokens, keys and client secrets of the
/// MCP servers people add, kept by `(person, server)`, sealed at rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserSecrets {
    /// Which store: `pg` (a sealed table in the orchestrator's own database) or `openbao` (a KV v2
    /// mount of a self-hosted OpenBao). The section of the store chosen is required.
    pub store: SecretStoreKind,
    /// The sealed Postgres store. Required with `store: pg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pg: Option<UserSecretsPg>,
    /// The OpenBao store. Required with `store: openbao`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openbao: Option<UserSecretsOpenbao>,
}

/// The OpenBao (or Vault) KV v2 store: where it is, which mount, and the token it is let in with.
/// OpenBao seals what it keeps, so there is no key here. The token is a reference, never a value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserSecretsOpenbao {
    /// The server's address: an `https` URL with a host and no credential, query or fragment
    /// (`https://bao.internal:8200`). A token never travels in the clear.
    #[schemars(length(min = 1, max = 2048))]
    pub address: String,
    /// The KV v2 mount (`secret` by default): 1 to 128 characters of `A-Z a-z 0-9 . _ -` and `/`,
    /// not starting or ending with `/`.
    #[serde(default = "default_openbao_mount")]
    #[schemars(length(min = 1, max = 128))]
    pub mount: String,
    /// The token the orchestrator reads and writes with, a secret.
    pub token: SecretRef,
    /// A file of PEM certificates the server's certificate is checked against, besides the system's
    /// own roots (a private authority). Absent: the system's roots alone. Relative to the
    /// configuration file's directory, read at startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub ca_file: Option<String>,
}

fn default_openbao_mount() -> String {
    "secret".to_owned()
}

/// The sealed Postgres store: the keys that seal, and the one that does now.
///
/// To rotate a key: add it to `keys`, make it `current`, restart, run `orchestrator secrets
/// rewrap`, and when it reports every secret under the new key, remove the old key from `keys`. A
/// secret sealed under a key that is not listed cannot be read (that server is unavailable until
/// the key is back).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserSecretsPg {
    /// The keys, 1 to 16. Any of them opens what it sealed.
    #[schemars(length(min = 1, max = 16))]
    pub keys: Vec<UserSecretKey>,
    /// The id of the key that seals every new secret and every secret that is re-sealed. It names
    /// one of `keys`.
    pub current: String,
}

/// One key of the sealed store.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserSecretKey {
    /// The key's name, written beside every secret it seals: 1 to 64 characters of `A-Z`, `a-z`,
    /// `0-9`, `.`, `_` and `-`, not used twice in `keys` (`k1`, `2026-10`).
    pub id: String,
    /// The key, a secret: 64 hexadecimal characters, 32 random bytes, as `openssl rand -hex 32`
    /// writes them (white space around them is cut).
    pub key: SecretRef,
}

/// People's own MCP servers (ADR 0046): a person adds a server of their own (a URL and how to
/// authenticate to it), and the orchestrator calls it for them with a credential it keeps for them.
/// **Off unless `enabled` is `true`**: with it off nothing is built, nothing is read from `secrets`
/// and nothing about the deployment's own `toolServers` changes. Adding a server also needs the
/// permission `tools.user.add`, which no role holds by default.
///
/// With `enabled` and no `secrets` section only servers that want no authentication (`none`) can be
/// added: a credential has nowhere to be kept, and the orchestrator refuses to keep one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserToolServers {
    /// Whether people may add MCP servers of their own (default `false`). When `true`, an id in
    /// `toolServers` may not start with `u-`: the ids of a person's servers do.
    #[serde(default)]
    pub enabled: bool,
    /// What the orchestrator may connect to for a person's server.
    #[serde(default)]
    pub egress: UserToolServersEgress,
    /// The OAuth client the orchestrator presents to the authorization servers of those servers.
    #[serde(default)]
    pub oauth: UserToolServersOauth,
}

/// The most entries of `userToolServers.egress.allow` or `deny`.
pub const MAX_EGRESS_PATTERNS: usize = 256;

/// The deployment's lists for the URL a person types (ADR 0046, decision 5). **Without them every
/// public host is allowed over `https`, and every private, loopback, link-local (the cloud's
/// metadata address among them) and reserved address is refused**, judged on the address a
/// connection is made to and not on the name. An entry is a host name (`mcp.example.com`), an
/// address (`203.0.113.7`, `[2001:db8::7]`) or `*.` and a domain (`*.example.com`: any subdomain,
/// not the domain itself).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserToolServersEgress {
    /// Hosts a person's server may be at, none (default: every public host). When it has entries,
    /// every host it does not name is refused. A host named exactly (or an address) may also
    /// resolve to a private address: that is an operator's choice. A `*.` entry never lifts the
    /// ban on private addresses, and nothing here lifts the ban on link-local, multicast and the
    /// other special ranges. At most 256 entries.
    #[serde(default)]
    #[schemars(length(max = 256))]
    pub allow: Vec<String>,
    /// Hosts that are refused whatever else is said, none. Same entries as `allow`; always wins.
    /// At most 256 entries.
    #[serde(default)]
    #[schemars(length(max = 256))]
    pub deny: Vec<String>,
    /// Also take `http` URLs (default `false`): for a development stack, where a server runs on a
    /// local port. **Refused when `server.environment` is `production`**: a credential would travel
    /// in the clear.
    #[serde(default)]
    pub allow_http: bool,
}

/// The default of `userToolServers.oauth.clientName`.
pub const DEFAULT_OAUTH_CLIENT_NAME: &str = "another-agentic-system";

fn default_oauth_client_name() -> String {
    DEFAULT_OAUTH_CLIENT_NAME.to_owned()
}

/// The OAuth client the orchestrator is to the authorization servers of a person's MCP servers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserToolServersOauth {
    /// The name of this orchestrator as an authorization server shows it to the person on the consent
    /// page: sent when a client is registered dynamically (RFC 7591) and written in the Client ID
    /// Metadata Document. 1 to 80 characters of one line, not blank (default
    /// `another-agentic-system`). **Say what the orchestrator is** (for example `Acme Chat`), never a
    /// person, a team or a server: anybody who holds `tools.user.add` can send a person the link to
    /// authorize a server of their own, and that name is what the person reads before they consent.
    #[serde(default = "default_oauth_client_name")]
    pub client_name: String,
    /// The `https` URL, with a path, of this orchestrator's Client ID Metadata Document, none
    /// (default). With it, an authorization server that supports such documents is given this URL
    /// as the `client_id` and registers nothing; the orchestrator serves the document at that URL.
    /// Without it that step of the registration order is skipped (a pre-registered client and
    /// dynamic registration remain). At most 2 KiB, no user name, password or fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_metadata_url: Option<String>,
    /// The address the person's browser comes back to after they authorize a server at its
    /// authorization server (the `redirect_uri` of the authorization, ADR 0046, slice 4c), none
    /// (default: `server.publicUrl` and `/api/user-tool-servers/oauth/callback`). Needed when
    /// `server.publicUrl` is not set, or is not an origin the orchestrator's API is reached at.
    /// `https`, or (outside production) `http` on `127.0.0.1` or `[::1]`; no user name, password,
    /// query or fragment; at most 2 KiB. **Its path must be exactly
    /// `/api/user-tool-servers/oauth/callback`**, the only path the orchestrator serves the
    /// callback at: the key moves the origin, never the path (the process exits 78 otherwise).
    /// **The edge must let a `GET` of this path through to the orchestrator with no sign-in**: the
    /// browser that comes back carries no session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_url: Option<String>,
}

impl Default for UserToolServersOauth {
    fn default() -> Self {
        UserToolServersOauth {
            client_name: default_oauth_client_name(),
            client_metadata_url: None,
            callback_url: None,
        }
    }
}

/// The path of the OAuth callback on this orchestrator (ADR 0046): `GET`, outside sign-in. The
/// default `userToolServers.oauth.callbackUrl` is `server.publicUrl` and this.
pub const OAUTH_CALLBACK_PATH: &str = "/api/user-tool-servers/oauth/callback";

impl Config {
    /// The address the browser comes back to after a person authorizes a server of their own (ADR
    /// 0046, slice 4c): `userToolServers.oauth.callbackUrl` if it is set, else `server.publicUrl`
    /// and [`OAUTH_CALLBACK_PATH`], else none. Not checked here: the rules do that.
    #[must_use]
    pub fn user_tool_callback_url(&self) -> Option<String> {
        if let Some(url) = self
            .user_tool_servers
            .as_ref()
            .and_then(|section| section.oauth.callback_url.as_ref())
        {
            return Some(url.clone());
        }
        let origin = url::Url::parse(self.server.public_url.as_deref()?).ok()?;
        origin
            .join(&self.oauth_callback_path())
            .ok()
            .map(String::from)
    }

    /// `server.basePath` as the routes use it: the empty string for the root (`/`, the default),
    /// else the path as written (`/chat`). A path the orchestrator serves is this and the route's
    /// own path (`/api/threads`). Not checked here: the rules do that.
    #[must_use]
    pub fn route_prefix(&self) -> &str {
        match self.server.base_path.as_deref() {
            None | Some("/") => "",
            Some(path) => path,
        }
    }

    /// The path the OAuth callback is served at: `server.basePath` and [`OAUTH_CALLBACK_PATH`].
    #[must_use]
    pub fn oauth_callback_path(&self) -> String {
        format!("{}{OAUTH_CALLBACK_PATH}", self.route_prefix())
    }
}

fn default_presign_ttl_secs() -> u64 {
    DEFAULT_PRESIGN_TTL_SECS
}

fn default_s3_region() -> String {
    DEFAULT_S3_REGION.to_owned()
}

fn default_s3_timeout_secs() -> u64 {
    60
}

/// The thread tools (`thread-tools/v1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThreadTools {
    /// The base URL under which agents reach this orchestrator, `http` or `https`. Both or
    /// neither of `url` and `secret`. Replaces `THREAD_TOOLS_URL`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The HMAC key of the tokens, a secret of at least 32 bytes. Replaces
    /// `THREAD_TOOLS_SECRET`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<SecretRef>,
    /// The previous key, for verifying only (a rotation): a secret of at least 32 bytes, not the
    /// current one. Replaces `THREAD_TOOLS_SECRET_PREVIOUS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_secret: Option<SecretRef>,
    /// Seconds a token lives, 60 to 86400 (default 7200). Replaces
    /// `THREAD_TOOLS_TOKEN_TTL_SECS`.
    #[serde(default = "default_token_ttl_secs")]
    #[schemars(range(min = 60, max = 86400))]
    pub token_ttl_secs: u64,
    /// The `Host` values the endpoint accepts, each `host` or `host:port` (default: the host of
    /// `url`). Replaces `THREAD_TOOLS_ALLOWED_HOSTS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub allowed_hosts: Option<Vec<String>>,
}

fn default_token_ttl_secs() -> u64 {
    7200
}

impl Default for ThreadTools {
    fn default() -> Self {
        ThreadTools {
            url: None,
            secret: None,
            previous_secret: None,
            token_ttl_secs: default_token_ttl_secs(),
            allowed_hosts: None,
        }
    }
}

/// The fewest seconds an assertion lives.
pub const MIN_PERSON_ASSERTION_TTL_SECS: u64 = 60;
/// The most seconds an assertion lives.
pub const MAX_PERSON_ASSERTION_TTL_SECS: u64 = 3600;
/// The lifetime of an assertion when `person.assertionTtlSecs` is not set.
pub const DEFAULT_PERSON_ASSERTION_TTL_SECS: u64 = 300;
/// The most keys `person.signing.keys` lists: the current one and the few a rotation keeps.
pub const MAX_PERSON_SIGNING_KEYS: usize = 8;

/// Who the person is, as an agent is told it (`identity/v1`, ADR 0064, `docs/api/person-v1.md`).
///
/// A message to an agent whose live card lists the extension carries an assertion the orchestrator
/// signs: a pseudonym of the person (never the e-mail), the thread, the job and the message, valid for a
/// few minutes. The agent checks it against the public keys the orchestrator serves at
/// `{issuer}/identity/v1/jwks.json` on the thread-tools surface. The section is **both-or-neither in
/// every role**: a worker signs, the control plane serves the keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Person {
    /// The address agents reach this orchestrator at: the `iss` of every assertion and the base of the
    /// keys' URL. An `http` or `https` URL with a host, no credentials, query, fragment or trailing slash.
    /// By convention the same as `threadTools.url`.
    pub issuer: String,
    /// The key the pseudonym of each person is derived with, a secret of at least 32 bytes. **It is
    /// never rotated**: a new key is a new person to every agent. It is not the key of another purpose:
    /// `threadTools.secret` and the sharing secrets are refused here.
    pub subject_key: SecretRef,
    /// The keys the assertions are signed with.
    pub signing: PersonSigning,
    /// Seconds an assertion lives, 60 to 3600 (default 300). An agent reads it from 30 seconds before it
    /// is issued to 29 after it ends.
    #[serde(default = "default_person_assertion_ttl_secs")]
    #[schemars(range(min = 60, max = 3600))]
    pub assertion_ttl_secs: u64,
    /// What each agent may be told beyond the pseudonym, by agent id. **An agent that is not named
    /// gets the pseudonym only**, whatever its card asks for.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub agents: BTreeMap<String, PersonAgent>,
}

fn default_person_assertion_ttl_secs() -> u64 {
    DEFAULT_PERSON_ASSERTION_TTL_SECS
}

/// The Ed25519 keys of `person`: one signs, the others stay published.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonSigning {
    /// The id of the key that signs. It names one of `keys`.
    pub current: String,
    /// The keys, 1 to 8. Every one is published in the JWKS; only `current` signs. A key that signed
    /// an assertion stays until the longest assertion it signed has expired, then it is taken out.
    #[schemars(length(min = 1, max = 8))]
    pub keys: Vec<PersonSigningKey>,
}

/// One signing key of `person`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonSigningKey {
    /// The key's `kid`, published with it: 1 to 64 characters of `A-Z`, `a-z`, `0-9`, `.`, `_` and `-`,
    /// not used twice in `keys`.
    pub id: String,
    /// The Ed25519 private key, a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`), by reference.
    pub key: SecretRef,
}

/// What `person` lets one agent be told.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonAgent {
    /// The claims the agent may be given beyond the pseudonym, when its card also asks for them. Today
    /// only `github`: the account the person linked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<PersonClaim>,
    /// The key this agent redeems the lease of a person's GitHub token with (ADR 0064, the last slice): a
    /// secret of at least 32 bytes, sent as `Authorization: Bearer` to `POST /thread-tools/{threadId}/person/lease` with
    /// the person's assertion. **Never the same as another key of the file.** Absent: the agent cannot lease
    /// a token. It needs `links.github`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_key: Option<SecretRef>,
}

/// A claim an agent may be told beyond the pseudonym (ADR 0064). Closed: a new claim is a new word.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PersonClaim {
    /// The GitHub account the person linked (`links.github` of the assertion).
    Github,
}

/// The default of `account.erase.keepDays` (ADR 0098, decision 4; the owner confirmed it on 2026-12-12).
pub const DEFAULT_ACCOUNT_KEEP_DAYS: u64 = 90;
/// The most `account.erase.keepDays` may be: a hundred years. The key refuses `0`, and no word stands for
/// "for ever".
pub const MAX_ACCOUNT_KEEP_DAYS: u64 = 36_500;
/// The default of [`Signup::invite_days`].
pub const DEFAULT_SIGNUP_INVITE_DAYS: u32 = 14;

/// The most days an invitation may last (`signup.inviteDays`).
pub const MAX_SIGNUP_INVITE_DAYS: u32 = 90;

fn default_signup_invite_days() -> u32 {
    DEFAULT_SIGNUP_INVITE_DAYS
}

/// How the sign-up gate lets people in (`signup.mode`). The field is a closed enum so that another way in (a
/// waitlist) is a new variant that fails to compile where it is not handled, and a new ADR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignupMode {
    /// A person is admitted by redeeming an invitation an operator issued for their address.
    #[default]
    InviteOnly,
    /// Sign-up is open. The operator's hook (`signup.hook`, required) is asked once, before a person's first run
    /// on an agent of their own or on one that does not declare that it runs no commands.
    Verify,
}

/// The sign-up gate (issue #295). The section as a whole is off until it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Signup {
    /// How people are let in: `invite_only` (the default) or `verify`.
    #[serde(default)]
    pub mode: SignupMode,
    /// How many days an invitation can be redeemed after it is issued, 1 to 90 (default 14). Unused with `mode: verify`.
    #[serde(default = "default_signup_invite_days")]
    #[schemars(range(min = 1, max = 90), default = "default_signup_invite_days")]
    pub invite_days: u32,
    /// The operator's verification hook (issue #295). Absent: no hook is called, and nothing about the gate
    /// changes. Written: when a person redeems an invitation, the orchestrator asks the hook first and
    /// admits them only when it says `allow`. With `mode: verify` it is required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<SignupHook>,
}

impl Default for Signup {
    fn default() -> Self {
        Signup {
            mode: SignupMode::InviteOnly,
            invite_days: DEFAULT_SIGNUP_INVITE_DAYS,
            hook: None,
        }
    }
}

/// The default of [`SignupHook::timeout_ms`], in milliseconds.
pub const DEFAULT_SIGNUP_HOOK_TIMEOUT_MS: u64 = 3000;
/// The shortest [`SignupHook::timeout_ms`].
pub const MIN_SIGNUP_HOOK_TIMEOUT_MS: u64 = 100;
/// The longest [`SignupHook::timeout_ms`].
pub const MAX_SIGNUP_HOOK_TIMEOUT_MS: u64 = 10_000;

fn default_signup_hook_timeout_ms() -> u64 {
    DEFAULT_SIGNUP_HOOK_TIMEOUT_MS
}

/// `signup.hook` (issue #295): the operator's verification hook, called when the gate admits a person.
/// The request is signed with HMAC-SHA256 and carries the person's e-mail address and the identity
/// provider's subject, never a token. A hook that fails, times out or answers badly refuses the sign-up
/// with 503 (it fails closed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignupHook {
    /// The one URL that is called: `https`, with a host, no user name or password and no fragment. No
    /// redirect is followed.
    pub url: String,
    /// The secret the request is signed with: a reference, never a value, at least 32 bytes
    /// (`openssl rand -hex 32`).
    pub secret: SecretRef,
    /// How long the whole call may take, 100 to 10000 milliseconds (default 3000).
    #[serde(default = "default_signup_hook_timeout_ms")]
    #[schemars(
        range(min = 100, max = 10000),
        default = "default_signup_hook_timeout_ms"
    )]
    pub timeout_ms: u64,
}

/// The kill switch (issue #295). The section as a whole is off until it is written, and it has no key
/// today: the section's presence is the switch. It is a struct, not a flag, so that a key can be added
/// without changing the file's shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KillSwitch {}

/// Shared projects (ADR 0139). The section's presence is the switch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Projects {
    /// The agent of every person's line, which finds the chat a message belongs in. It needs `thread-tools/v1`. Absent:
    /// the first agent the person may use. Changing it gives everybody a new line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_agent: Option<String>,
    /// The model gateway, which counts a project's work for its owner. Absent, no pledge is checked before it is kept, and
    /// `getProjectUsage` answers 404 `projects_off`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway: Option<ProjectsGateway>,
    /// The server that keeps the documents of projects. Absent: a project has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documents: Option<ProjectDocuments>,
}

/// Where the documents of shared projects are: one server of `toolServers`, which the agents of a project read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectDocuments {
    /// The id of a server in `toolServers` that takes the person's stamp (`personStamp`). The agents of a project's chat
    /// read it at its `url`, `/projects/` and the project's id.
    pub server: String,
    /// The `http` or `https` URL at which the same server erases a project that is deleted: `DELETE`, with a `/` and the
    /// project's id added.
    pub erase_url: String,
}

/// The model gateway's internal listener, which the orchestrator calls about a project's pledge and usage. Each call is
/// signed with the orchestrator's own leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsGateway {
    /// The internal listener's address: an `http` or `https` URL with a host and no user name, password, query or
    /// fragment.
    #[schemars(length(min = 1, max = 2048))]
    pub url: String,
    /// The name every signed call is bound to. **It must equal the gateway's own `identity.signedAgents.audience`.**
    #[schemars(length(min = 1, max = 253))]
    pub audience: String,
    /// A file of PEM certificates the gateway's certificate is checked against, besides the system's roots. Relative to
    /// the configuration file's directory, read at start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub ca_file: Option<String>,
}

/// The most models `modelRelay.models` lists.
pub const MAX_RELAY_MODELS: usize = 16;
/// The largest value of `modelRelay.maxRequestBytes`: 64 MiB.
pub const MAX_RELAY_REQUEST_BYTES: usize = 64 << 20;
/// The largest value of `modelRelay.maxConcurrentPerThread`.
pub const MAX_RELAY_CONCURRENT: usize = 64;
/// The largest value of `modelRelay.maxCallSecs`.
pub const MAX_RELAY_CALL_SECS: u64 = 3600;

/// The model relay (`model-relay/v1`, ADR 0063). Its tokens live as long as `threadTools.tokenTtlSecs`
/// says and are accepted under the hosts of `threadTools.allowedHosts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRelay {
    /// The models an agent may call and a person may pick, 1 to 16, no id twice.
    #[schemars(length(min = 1, max = 16))]
    pub models: Vec<ModelRelayModel>,
    /// The id a call that names no model takes (default: the first of `models`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// The agents that are given the relay when their card lists it: agent ids, or `"*"` for every
    /// agent (default `["*"]`).
    #[serde(default = "every_agent")]
    #[schemars(length(min = 1))]
    pub agents: Vec<String>,
    /// Most tokens all callers of one thread may spend through the relay, for the thread's life
    /// (default: no bound but the person's own `limits`). A call that starts under it may end over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub thread_token_budget: Option<u64>,
    /// The largest call an agent may send, in bytes, 1024 to 67108864 (default 8388608).
    #[serde(default = "default_relay_request_bytes")]
    #[schemars(range(min = 1024, max = 67_108_864))]
    pub max_request_bytes: usize,
    /// How many calls one thread may have open at once on one replica, 1 to 64 (default 8).
    #[serde(default = "default_relay_concurrent")]
    #[schemars(range(min = 1, max = 64))]
    pub max_concurrent_per_thread: usize,
    /// Seconds to connect to the endpoint, 1 to 3600 (default 10).
    #[serde(default = "default_relay_connect_secs")]
    #[schemars(range(min = 1, max = 3600))]
    pub connect_timeout_secs: u64,
    /// Seconds until the first byte of an answer, and for the whole of one that is not a stream, 1 to
    /// 3600 (default 120).
    #[serde(default = "default_relay_first_byte_secs")]
    #[schemars(range(min = 1, max = 3600))]
    pub first_byte_timeout_secs: u64,
    /// Seconds between two chunks of a stream, 1 to 3600 (default 60).
    #[serde(default = "default_relay_idle_secs")]
    #[schemars(range(min = 1, max = 3600))]
    pub idle_secs: u64,
    /// Seconds a whole call may take, 1 to 3600 (default 900).
    #[serde(default = "default_relay_call_secs")]
    #[schemars(range(min = 1, max = 3600))]
    pub max_call_secs: u64,
}

fn every_agent() -> Vec<String> {
    vec!["*".to_owned()]
}

fn default_relay_request_bytes() -> usize {
    8 << 20
}

fn default_relay_concurrent() -> usize {
    8
}

fn default_relay_connect_secs() -> u64 {
    10
}

fn default_relay_first_byte_secs() -> u64 {
    120
}

fn default_relay_idle_secs() -> u64 {
    60
}

fn default_relay_call_secs() -> u64 {
    900
}

/// One model of the relay. The agent and the person see `id` and `label`, never the endpoint or the
/// name the model has there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRelayModel {
    /// Our name of it, what a call sends: 1 to 64 characters of `a-z0-9._-`, and not one that begins with
    /// `own.`, which names a person's own model.
    #[schemars(length(min = 1, max = 64), regex(pattern = r"^[a-z0-9._-]+$"))]
    pub id: String,
    /// The name a person reads, 1 to 64 characters (default: the id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 64))]
    pub label: Option<String>,
    /// The endpoint that serves it, a name of `models.endpoints`.
    pub endpoint: String,
    /// The name it has there.
    #[schemars(length(min = 1))]
    pub upstream: String,
    /// Its context window in tokens, told to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub context_window: Option<u64>,
}

/// A person's memory (ADR 0091). The section as a whole is off until it is written, and it has no key
/// today: the section's presence is the switch. It is a struct, not a flag, so that a key can be added
/// without changing the file's shape. The limits (200 notes of 1,024 bytes) are the contract's, not keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonMemory {}

/// What a rule limits (issue #282). The names are the meters'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum LimitResource {
    /// The person's jobs that have not finished. No `window`. `onExceed`: `refuse` (the default) or `queue`.
    RunsAtOnce,
    /// The person's messages in a sliding `window`: `minute`, `hour` or `day`. `onExceed`: `refuse` or `pause`.
    Messages,
    /// The person's tokens in the UTC calendar `window`: `month`. `onExceed`: `refuse` or `pause`.
    Tokens,
    /// The threads the person owns, archived ones included. No `window`. `max` is a number of threads. `onExceed`:
    /// `refuse` only.
    Threads,
    /// The bytes of the files the person keeps (their uploads). No `window`. `max` is in bytes. `onExceed`:
    /// `refuse` only.
    FileStorage,
    /// The largest CPU limit the sandbox of one run may have, in millicores. No `window`. `onExceed`: `refuse` only.
    SandboxCpu,
    /// The largest memory limit the sandbox of one run may have, in bytes. No `window`. `onExceed`: `refuse` only.
    SandboxMemory,
    /// The seconds the commands of the person's sandboxes run in the UTC calendar `window`: `day` or `month`. `max`
    /// is in seconds. `onExceed`: `refuse` only.
    SandboxTime,
}

/// The window a rule counts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum LimitWindow {
    /// The last 60 seconds.
    Minute,
    /// The last 3600 seconds.
    Hour,
    /// The last 86400 seconds; for `sandboxTime`, the current UTC calendar day.
    Day,
    /// The current UTC calendar month.
    Month,
}

/// What happens to work that would go over a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum LimitOnExceed {
    /// The work is refused now: 429 `over_limit`, or 403 `allowance_spent` for tokens.
    Refuse,
    /// The run waits for a slot, up to `waitSecs`, then is refused. Only `runsAtOnce`.
    Queue,
    /// The work is held until the window turns: 429 `over_limit` with `Retry-After` set to the turn. Only a
    /// resource with a window.
    Pause,
}

/// Whom a rule is for: exactly one of the three. The most specific rule wins: person, then group, then role, then
/// the rules that name nobody (the default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum LimitAppliesTo {
    /// Every person who carries this role (a name `auth.roles` defines, or `user` or `admin`).
    Role(String),
    /// Every member of the group `limits.groups` names.
    Group(String),
    /// One person, by their key (normally the e-mail address).
    Person(String),
}

/// One limit (issue #282).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LimitRule {
    /// What it limits.
    pub resource: LimitResource,
    /// The window it counts in. Absent exactly for `runsAtOnce`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<LimitWindow>,
    /// The most the person may use in the window; at least 1.
    #[schemars(range(min = 1))]
    pub max: u64,
    /// Whom it is for. Absent: everybody (the default level), except an administrator. Not allowed inside a
    /// profile: the person assigned the profile is the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applies_to: Option<LimitAppliesTo>,
    /// What happens to the work that would go over it. Absent: `refuse`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_exceed: Option<LimitOnExceed>,
    /// With `queue`: seconds a run waits for a slot before it is refused, at least 1. Absent: 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub wait_secs: Option<u64>,
}

/// The `limits` section (issue #282). The section as a whole is off until it is written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Limits {
    /// Named groups of people, by key: `{ pilots: [a@example.com] }`. A rule's `appliesTo.group` names one. At most
    /// 50 groups of 1000 people.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, Vec<String>>,
    /// Named bundles of rules, such as `free` or `team`. An operator assigns one to a person
    /// (`assignProfile`); its rules then count at the person's level. A name is 1 to 64 characters of lower-case
    /// letters, digits, `-` and `_`. At most 50 profiles.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, Vec<LimitRule>>,
    /// The rules. A rule is identified by its target, resource and window; one is written once. At most 200.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<LimitRule>,
}

/// The most characters `account.erase.identityNote` may have.
pub const MAX_IDENTITY_NOTE_CHARS: usize = 500;

/// What a person's own account is (ADR 0098). The section is **off unless `erase` is named**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    /// Erasing the account. Absent: the account cannot be erased and `deleteAccount` answers 404.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erase: Option<AccountErase>,
}

/// Deleting an account erases what a person owns and keeps only counts, for a set time (ADR 0098).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountErase {
    /// How many days the counts of the usage ledger of an erased person are kept, under a pseudonym that
    /// is not their key, 1 to 36500 (default 90). `0` is not a value, and nothing means "for ever": a
    /// deleted person's counts are not kept without an end. The ledger's own `usage.retentionMonths`
    /// still applies, and the shorter of the two wins.
    #[serde(default = "default_account_keep_days")]
    #[schemars(range(min = 1, max = 36500))]
    pub keep_days: u64,
    /// Where the operator says a person deletes their account at the identity provider, which this
    /// system never holds: shown in the answer of `deleteAccount` and in the web's dialog. Plain text,
    /// at most 500 characters (default empty: the answer says only that the identity provider's account
    /// is the operator's).
    #[serde(default)]
    #[schemars(length(max = 500))]
    pub identity_note: String,
    /// The name of the environment variable that holds the secret the pseudonym is made with (a keyed
    /// hash of the person's key): at least 32 characters. Required. The process does not start when the
    /// variable is unset or too short (exit 78). Changing it does not change the pseudonyms already made;
    /// the rows they name are deleted at the end of `keepDays`.
    pub pseudonym_key_env: String,
}

fn default_account_keep_days() -> u64 {
    DEFAULT_ACCOUNT_KEEP_DAYS
}

/// The most characters of `push.webPush.subject`.
pub const MAX_VAPID_SUBJECT_CHARS: usize = 256;

/// Push notifications (ADR 0077, the owner's decision of 2026-12-12, Q42 and Q50). **Off unless a channel is
/// named**; today the one channel is `webPush`, which serves Web Push and UnifiedPush.
///
/// A device's address (an endpoint, a token, a topic, the Web Push keys) is a capability to push to that
/// device. The orchestrator seals it in the store of `secrets` and keeps only a keyed digest of it beside the
/// device, made with `addressKey`. The section is read by every role that serves routes or sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Push {
    /// The key the digest of a device's address is made with (HMAC-SHA-256), a secret of at least 32 bytes.
    /// A person registering the same address again is the same device because the digest is the same, so
    /// **changing the key makes every registered device new**: they must register again. It is not the key
    /// of another purpose: `threadTools.secret`, `sharing.secret` and `person.subjectKey` are refused here.
    pub address_key: SecretRef,
    /// Web Push (RFC 8030, RFC 8291, RFC 8292), which serves the browsers and the UnifiedPush distributors.
    /// Absent: no Web Push device can be registered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_push: Option<PushWebPush>,
}

/// The identity this orchestrator presents to a push service (VAPID, RFC 8292).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushWebPush {
    /// The VAPID private key, a secret by reference: the 32 octets of a P-256 private scalar as base64url
    /// without padding, which `npx web-push generate-vapid-keys` prints. The public half is derived from it
    /// and served to the web by `getConfig` as `notifications.vapidPublicKey`. Changing it makes every
    /// browser subscription refuse the next push, so the web subscribes again.
    pub vapid_private_key: SecretRef,
    /// The contact of RFC 8292 section 2.1, which a push service uses to reach the operator: a `mailto:`
    /// or an `https:` URI of at most 256 characters, none a control character or a double quote.
    #[schemars(length(min = 8, max = 256))]
    pub subject: String,
    /// **For a development or test stack only** (the local stack's push scenario, `cargo xtask dev e2e notify`): says
    /// that this process is such a stack, so that `testOnlyEgressAllow` is read. Default `false`. **Refused when
    /// `server.environment` is `production`.** Setting it makes the process log a loud warning at startup.
    #[serde(default)]
    pub test_only: bool,
    /// **For a development or test stack only.** Exact host names (`mock-push`, never an address or a `*.`
    /// entry) that the egress guard of ADR 0046 lets a push endpoint name even when they resolve to a private
    /// address: the one host of a mock push service on the stack's own network. Default none. **Refused unless
    /// `testOnly` is `true`**, and refused when `server.environment` is `production`. The guard is not weakened
    /// for any other host: `https` is still required, and every other private, loopback and link-local address
    /// is still refused. At most 8 entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 8))]
    pub test_only_egress_allow: Vec<String>,
}

/// The most redirect addresses `links.github.redirectUris` lists.
pub const MAX_LINK_REDIRECT_URIS: usize = 8;
/// The address of GitHub's web side when `links.github.webUrl` is not set.
pub const DEFAULT_GITHUB_WEB_URL: &str = "https://github.com";
/// The address of GitHub's API when `links.github.apiUrl` is not set.
pub const DEFAULT_GITHUB_API_URL: &str = "https://api.github.com";

/// The accounts a person may link to their own (ADR 0064). **Off unless a provider is named.**
///
/// A person authorizes the GitHub App in their browser, and the orchestrator keeps the tokens sealed in
/// the store of `secrets`, so that a coder can ask GitHub whether the person may touch a repository. The
/// section needs `secrets`. It is read by every role that serves routes; a worker opens nothing for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Links {
    /// GitHub, through the user authorization of a GitHub App. Absent: GitHub cannot be linked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<LinksGithub>,
}

/// The GitHub App a person authorizes to link their account (ADR 0064, decision 4). It is the same App as
/// the coder's: the orchestrator holds its client secret, the coder its private key. In the App's
/// settings, "Expiring user authorization tokens" stays on, and `redirectUris` are listed as callback URLs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinksGithub {
    /// The App's client id: 1 to 128 characters, no space or control character (`Iv1.example`).
    #[schemars(length(min = 1, max = 128))]
    pub client_id: String,
    /// The App's client secret, a secret by reference. It is sent to GitHub in the token exchange and
    /// the revocation, and is in no response, log or table.
    pub client_secret: SecretRef,
    /// GitHub's web address, where the person authorizes and the code is exchanged (default
    /// `https://github.com`). Set it for GitHub Enterprise Server and for a test mock. An `http` or
    /// `https` URL with a host, no credentials, query or fragment, and no trailing slash.
    #[serde(default = "default_github_web_url")]
    pub web_url: String,
    /// GitHub's API address, where the person's account is read and a grant is revoked (default
    /// `https://api.github.com`). The same shape as `webUrl`.
    #[serde(default = "default_github_api_url")]
    pub api_url: String,
    /// The pages of the client the browser may come back to, 1 to 8: `https`, or `http` on a loopback IP
    /// literal (a desktop app's listener). A request to start a link names one of them, exactly. Each
    /// is also a callback URL of the GitHub App.
    #[schemars(length(min = 1, max = 8))]
    pub redirect_uris: Vec<String>,
    /// Seconds a lease of the person's access token lasts, 60 to 3600 (default 600; ADR 0064, the last slice).
    /// A coder that redeems a lease may use the token until then and asks again after. The token is
    /// refreshed first when it would end sooner. It is used only when an agent has a `person.agents.<id>.leaseKey`.
    #[serde(default = "default_github_lease_ttl_secs")]
    #[schemars(range(min = 60, max = 3600))]
    pub lease_ttl_secs: u64,
    /// Seconds after its first lease that a coder may go on renewing it without a fresh assertion, 0 to 86400
    /// (default 14400; ADR 0064 amendment). **0 turns renewal off**: the lease answer carries no renewal handle and
    /// a job that outlives its assertion cannot lease again. A renewal is refused after this time, and always
    /// when the lease it renews has ended, the job is over or the person unlinked.
    #[serde(default = "default_github_lease_renew_max_secs")]
    #[schemars(range(min = 0, max = 86400))]
    pub lease_renew_max_secs: u64,
    /// The most requests, lease and renewal together, one agent's lease key may make in a minute, 1 to 600
    /// (default 30; ADR 0064 amendment). More is `429` with `Retry-After`. Requests that present no known key
    /// share one bucket of the same size. The count is kept in the memory of each replica.
    #[serde(default = "default_github_lease_rate_per_minute")]
    #[schemars(range(min = 1, max = 600))]
    pub lease_rate_per_minute: u32,
    /// Where the count of `leaseRatePerMinute` is kept (default `memory`: each replica counts for itself). `postgres`
    /// and `redis` share one count between replicas (ADR 0064 amendment).
    #[serde(default)]
    pub lease_rate_limit: LeaseRateLimit,
}

/// `links.github.leaseRateLimit`: the store of the lease routes' token buckets (the `RateLimiter` port).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeaseRateLimit {
    /// `memory` (default): the memory of each process, for development, tests and one replica; a restart empties it.
    /// `postgres`: the orchestrator's own database (table `rate_buckets`), one statement per request. `redis`: the Redis
    /// of `redis`, one script per request.
    #[serde(default)]
    pub backend: LeaseRateLimitBackend,
    /// The Redis the buckets are kept in. Needed with `backend: redis`, refused with another backend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redis: Option<LeaseRateLimitRedis>,
}

/// The store `links.github.leaseRateLimit.backend` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LeaseRateLimitBackend {
    /// The memory of each process.
    #[default]
    Memory,
    /// The orchestrator's own PostgreSQL.
    Postgres,
    /// A Redis.
    Redis,
}

/// `links.github.leaseRateLimit.redis`: the Redis of the buckets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeaseRateLimitRedis {
    /// The URL, `redis://` or `rediss://`, with the user and password: a reference, never a value.
    pub url: SecretRef,
    /// The URL is a seed node of a Redis cluster (default false).
    #[serde(default)]
    pub cluster: bool,
    /// The path of a PEM file with the CA a `rediss://` server's certificate is checked against, beside the default
    /// roots. Absent: the default roots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_file: Option<String>,
    /// The prefix of the keys (default `orchestrator:lease:`), no space. Give the Redis user of this process write
    /// access to it.
    #[serde(default = "default_lease_rate_limit_prefix")]
    pub prefix: String,
}

fn default_lease_rate_limit_prefix() -> String {
    "orchestrator:lease:".to_owned()
}

/// The fewest seconds a lease of a token lasts.
pub const MIN_GITHUB_LEASE_TTL_SECS: u64 = 60;
/// The most seconds a lease of a token lasts.
pub const MAX_GITHUB_LEASE_TTL_SECS: u64 = 3600;
/// The lifetime of a lease when `links.github.leaseTtlSecs` is not set.
pub const DEFAULT_GITHUB_LEASE_TTL_SECS: u64 = 600;

fn default_github_lease_ttl_secs() -> u64 {
    DEFAULT_GITHUB_LEASE_TTL_SECS
}

/// The most seconds renewal may go on after the first lease.
pub const MAX_GITHUB_LEASE_RENEW_SECS: u64 = 86_400;
/// The renewal window when `links.github.leaseRenewMaxSecs` is not set: four hours.
pub const DEFAULT_GITHUB_LEASE_RENEW_MAX_SECS: u64 = 14_400;
/// The fewest lease requests per minute of one key.
pub const MIN_GITHUB_LEASE_RATE_PER_MINUTE: u32 = 1;
/// The most lease requests per minute of one key.
pub const MAX_GITHUB_LEASE_RATE_PER_MINUTE: u32 = 600;
/// The lease requests per minute of one key when `links.github.leaseRatePerMinute` is not set.
pub const DEFAULT_GITHUB_LEASE_RATE_PER_MINUTE: u32 = 30;

fn default_github_lease_renew_max_secs() -> u64 {
    DEFAULT_GITHUB_LEASE_RENEW_MAX_SECS
}

fn default_github_lease_rate_per_minute() -> u32 {
    DEFAULT_GITHUB_LEASE_RATE_PER_MINUTE
}

fn default_github_web_url() -> String {
    DEFAULT_GITHUB_WEB_URL.to_owned()
}

fn default_github_api_url() -> String {
    DEFAULT_GITHUB_API_URL.to_owned()
}

/// What a deployment allows a thread to be shared as (ADR 0040): the **cap** on every thread's
/// visibility. What is served is the narrower of the thread's own visibility and this, read when a
/// link is opened: lowering it narrows every link at once with no data change, and raising it
/// again brings them back. It is read once at startup, so a change is a restart, which also ends
/// every open stream.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SharingMode {
    /// Nothing is shared and nothing can be: every link answers 404, and an owner can still take
    /// a link down.
    #[default]
    Disabled,
    /// Signed-in people who have the link may read a thread its owner shared.
    Internal,
    /// Anybody who has the link may read a thread its owner shared, signed in or not. Needs the
    /// rate limit of the public routes, which is always on.
    Public,
}

impl SharingMode {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            SharingMode::Disabled => "disabled",
            SharingMode::Internal => "internal",
            SharingMode::Public => "public",
        }
    }
}

/// Sharing a thread by a revocable link (ADR 0040).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sharing {
    /// The cap: `disabled` (the default), `internal` or `public`.
    #[serde(default)]
    pub mode: SharingMode,
    /// The secret a link's MAC is made under: a secret of at least 32 bytes, never the same as
    /// `threadTools.secret`. Required unless `mode` is `disabled`. Losing it ends every link until
    /// the owners copy them again (the server recomputes a link from the thread's row).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<SecretRef>,
    /// The previous secret, for verifying only (a rotation): links made under either still open.
    /// A secret of at least 32 bytes, not the current one. Needs `secret`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_secret: Option<SecretRef>,
    /// What a public reader may see beyond the default. Only with `mode: public`: a key that does
    /// nothing is an error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public: Option<SharingPublic>,
    /// The limits of the public routes, per process unless `backend` says otherwise. Only with
    /// `mode: public`; the defaults are the ADR's starting numbers, not yet measured under load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit: Option<SharingRateLimit>,
}

/// What a public reader sees beyond the default (`sharing.public`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharingPublic {
    /// A public reader sees the input and output of steps, not only their labels (default
    /// `false`). They are already redacted and capped (ADR 0030), and are where tools echo the
    /// most.
    #[serde(default)]
    pub step_io: bool,
    /// A public reader can open the thread's files (default `false`).
    #[serde(default)]
    pub files: bool,
}

/// The limits of the public routes (ADR 0040, section 10): a token bucket per link and one for all
/// of them, and a ceiling on open streams. Every failure of these routes counts against the shared
/// bucket, so guessing tokens is throttled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharingRateLimit {
    /// Requests a second for one link, 1 to 1000 (default 10).
    #[serde(default = "default_per_link")]
    #[schemars(range(min = 1, max = 1000))]
    pub per_link_per_second: u64,
    /// Requests a second for all links together, 1 to 10000 (default 100).
    #[serde(default = "default_total")]
    #[schemars(range(min = 1, max = 10000))]
    pub total_per_second: u64,
    /// Open streams for one link, 1 to 100 (default 5).
    #[serde(default = "default_streams_per_link")]
    #[schemars(range(min = 1, max = 100))]
    pub streams_per_link: u64,
    /// Open streams for all links together, 1 to 1000 (default 50).
    #[serde(default = "default_streams_total")]
    #[schemars(range(min = 1, max = 1000))]
    pub streams_total: u64,
    /// Where the request buckets are kept (default `memory`: each replica counts for itself).
    /// `postgres` shares one count between replicas, in the orchestrator's own database; `redis`
    /// does it in the Redis of `redis`. Open streams are always counted per process. A store that
    /// cannot answer makes the public routes answer `503`.
    #[serde(default)]
    pub backend: SharingRateLimitBackend,
    /// The Redis the buckets are kept in. Needed with `backend: redis`, refused with another backend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redis: Option<SharingRateLimitRedis>,
}

/// The store `sharing.rateLimit.backend` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SharingRateLimitBackend {
    /// The memory of each process.
    #[default]
    Memory,
    /// The orchestrator's own PostgreSQL (table `rate_buckets`).
    Postgres,
    /// A Redis.
    Redis,
}

/// `sharing.rateLimit.redis`: the Redis of the buckets, in the shape of `links.github.leaseRateLimit.redis`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharingRateLimitRedis {
    /// The URL, `redis://` or `rediss://`, with the user and password: a reference, never a value.
    pub url: SecretRef,
    /// The URL is a seed node of a Redis cluster (default false).
    #[serde(default)]
    pub cluster: bool,
    /// The path of a PEM file with the CA a `rediss://` server's certificate is checked against, beside the default
    /// roots. Absent: the default roots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_file: Option<String>,
    /// The prefix of the keys (default `orchestrator:share:`), no space. Give the Redis user of this process write
    /// access to it.
    #[serde(default = "default_sharing_rate_limit_prefix")]
    pub prefix: String,
}

fn default_sharing_rate_limit_prefix() -> String {
    "orchestrator:share:".to_owned()
}

fn default_per_link() -> u64 {
    10
}

fn default_total() -> u64 {
    100
}

fn default_streams_per_link() -> u64 {
    5
}

fn default_streams_total() -> u64 {
    50
}

impl Default for SharingRateLimit {
    fn default() -> Self {
        SharingRateLimit {
            per_link_per_second: default_per_link(),
            total_per_second: default_total(),
            streams_per_link: default_streams_per_link(),
            streams_total: default_streams_total(),
            backend: SharingRateLimitBackend::default(),
            redis: None,
        }
    }
}

/// The MCP server surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mcp {
    /// The tokens file: a YAML list of `{user, tokenEnv}`, relative to this file's directory.
    /// Without one, only the API keys people make for themselves get in. Replaces `MCP_TOKENS_FILE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub tokens_file: Option<String>,
    /// The `Host` values the server accepts, each `host` or `host:port`. Required when `mcp` is
    /// mounted by a role that serves routes. Replaces `MCP_ALLOWED_HOSTS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub allowed_hosts: Option<Vec<String>>,
    /// Browser origins let through, each `http(s)://host[:port]` (default none). Replaces
    /// `MCP_ALLOWED_ORIGINS`.
    #[serde(default)]
    pub allowed_origins: Vec<String>,
    /// The largest `timeout_secs` of `wait_for_job`, 1 to 86400 (default 3600). Replaces
    /// `MCP_WAIT_MAX_SECS`.
    #[serde(default = "default_wait_max_secs")]
    #[schemars(range(min = 1, max = 86400))]
    pub wait_max_secs: u64,
    /// The most `wait_for_job` calls this process holds open, at least 1 (default 256). Replaces
    /// `MCP_WAIT_MAX_CONCURRENT`.
    #[serde(default = "default_wait_max_concurrent")]
    #[schemars(range(min = 1))]
    pub wait_max_concurrent: u64,
    /// The most one user may hold open, at least 1 (default 16). Replaces
    /// `MCP_WAIT_MAX_PER_USER`.
    #[serde(default = "default_wait_max_per_user")]
    #[schemars(range(min = 1))]
    pub wait_max_per_user: u64,
}

fn default_wait_max_secs() -> u64 {
    3600
}

fn default_wait_max_concurrent() -> u64 {
    256
}

fn default_wait_max_per_user() -> u64 {
    16
}

impl Default for Mcp {
    fn default() -> Self {
        Mcp {
            tokens_file: None,
            allowed_hosts: None,
            allowed_origins: Vec::new(),
            wait_max_secs: default_wait_max_secs(),
            wait_max_concurrent: default_wait_max_concurrent(),
            wait_max_per_user: default_wait_max_per_user(),
        }
    }
}

/// The webhook surfaces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Webhooks {
    /// `POST /webhooks/ci`. Required when the surface `webhook-generic` is mounted by a role
    /// that serves routes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generic: Option<WebhookGeneric>,
    /// `POST /webhooks/github`. Required when the surface `webhook-github` is mounted by a role
    /// that serves routes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<WebhookGithub>,
    /// `POST /github/apps/{hook}/webhook`, the webhooks of each person's GitHub App (ADR 0136). Required when
    /// the surface `webhook-github-apps` is mounted by a role that serves routes; it also needs `provisioner`
    /// (the platform's registry finds the App of a hook).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_apps: Option<WebhookGithubApps>,
}

/// Who may start work from GitHub: the `author_association` of the payload (ADR 0136, `safety.md`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GithubAssociation {
    /// The owner of the repository.
    Owner,
    /// A member of the organization that owns it.
    Member,
    /// A person invited to collaborate.
    Collaborator,
    /// Someone who has a commit in the repository. Widening to it is the person's choice.
    Contributor,
}

impl GithubAssociation {
    /// The value GitHub sends.
    pub const fn as_str(self) -> &'static str {
        match self {
            GithubAssociation::Owner => "OWNER",
            GithubAssociation::Member => "MEMBER",
            GithubAssociation::Collaborator => "COLLABORATOR",
            GithubAssociation::Contributor => "CONTRIBUTOR",
        }
    }
}

/// The webhooks of the GitHub Apps of the people (ADR 0136). Every default is the most conservative choice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebhookGithubApps {
    /// Where the platform wrote each App's secrets in OpenBao's KV v2 (default `github-apps`): a path the
    /// registry names that is not under it is refused. The orchestrator **reads** here and never writes.
    #[serde(default = "default_github_apps_secrets_path")]
    #[schemars(length(min = 1, max = 128))]
    pub secrets_path: String,
    /// OpenBao, where the App's webhook secret is read.
    pub openbao: GithubAppsOpenBao,
    /// The most bytes of a delivery, 1 KiB to 25 MiB (default 5242880, GitHub's own limit).
    #[serde(default = "default_github_apps_body_limit")]
    #[schemars(range(min = 1024, max = 26_214_400))]
    pub body_limit_bytes: u64,
    /// Seconds a delivery may take to arrive and be answered, 1 to 60 (default 10, GitHub's own limit).
    #[serde(default = "default_github_apps_read_timeout")]
    #[schemars(range(min = 1, max = 60))]
    pub read_timeout_secs: u64,
    /// Seconds old the event's own date may be, 60 to 2592000 (default 259200, three days: GitHub's
    /// redelivery window).
    #[serde(default = "default_github_apps_max_age")]
    #[schemars(range(min = 60, max = 2_592_000))]
    pub max_age_secs: u64,
    /// Who may start work, by the `author_association` of the payload, at least one (default `OWNER`,
    /// `MEMBER`, `COLLABORATOR`).
    #[serde(default = "default_github_apps_triggers")]
    #[schemars(length(min = 1, max = 4))]
    pub triggers: Vec<GithubAssociation>,
    /// The label that starts a run, and the prefix of `<label>:<name>`, which picks one of the person's
    /// Kombis (default `kombi`). Lower-case letters, digits and `-`.
    #[serde(default = "default_github_apps_label")]
    #[schemars(length(min = 1, max = 40))]
    pub label: String,
    /// Whether a mention of the App's bot starts a run (default true).
    #[serde(default = "default_true")]
    pub mention: bool,
    /// Where an event goes when the App is the person's and no label names a Kombi: an agent id (default
    /// `coder`, the agent the deployment provisions).
    #[serde(default = "default_github_apps_agent")]
    #[schemars(length(min = 1, max = 64))]
    pub default_agent: String,
    /// The hourly limits.
    #[serde(default)]
    pub limits: GithubAppsLimits,
}

fn default_github_apps_secrets_path() -> String {
    "github-apps".to_owned()
}
const fn default_github_apps_body_limit() -> u64 {
    5 * 1024 * 1024
}
const fn default_github_apps_read_timeout() -> u64 {
    10
}
const fn default_github_apps_max_age() -> u64 {
    3 * 86_400
}
fn default_github_apps_triggers() -> Vec<GithubAssociation> {
    vec![
        GithubAssociation::Owner,
        GithubAssociation::Member,
        GithubAssociation::Collaborator,
    ]
}
fn default_github_apps_label() -> String {
    "kombi".to_owned()
}
fn default_github_apps_agent() -> String {
    "coder".to_owned()
}

/// The hourly limits of one App (ADR 0136, `safety.md`), counted from stored rows when a delivery arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppsLimits {
    /// Runs one App starts in an hour, at least 1 (default 10).
    #[serde(default = "default_github_starts")]
    #[schemars(range(min = 1))]
    pub starts_per_hour: u32,
    /// Runs one sender starts on one App in an hour, at least 1 (default 3).
    #[serde(default = "default_github_sender_starts")]
    #[schemars(range(min = 1))]
    pub starts_per_sender_per_hour: u32,
    /// Deliveries one App acts on in an hour, at least 1 (default 600); past it work is kept as a
    /// notification only.
    #[serde(default = "default_github_deliveries")]
    #[schemars(range(min = 1))]
    pub deliveries_per_hour: u32,
}

impl Default for GithubAppsLimits {
    fn default() -> Self {
        Self {
            starts_per_hour: default_github_starts(),
            starts_per_sender_per_hour: default_github_sender_starts(),
            deliveries_per_hour: default_github_deliveries(),
        }
    }
}

const fn default_github_starts() -> u32 {
    10
}
const fn default_github_sender_starts() -> u32 {
    3
}
const fn default_github_deliveries() -> u32 {
    600
}

/// OpenBao, as the App webhook reader sees it: a login over the pod's service account, and a read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppsOpenBao {
    /// OpenBao's address: an `http` or `https` URL with a host and no user name, password, query or fragment.
    #[schemars(length(min = 1, max = 2048))]
    pub address: String,
    /// A file of PEM certificates OpenBao's certificate is checked against, besides the system's roots.
    /// Relative to the configuration file's directory, read at startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub ca_file: Option<String>,
    /// The KV v2 mount (default `secret`).
    #[serde(default = "default_github_apps_kv_mount")]
    #[schemars(length(min = 1, max = 128))]
    pub mount: String,
    /// The Kubernetes auth method's mount (default `kubernetes`).
    #[serde(default = "default_pki_kubernetes_mount")]
    #[schemars(length(min = 1, max = 128))]
    pub kubernetes_mount: String,
    /// The role the pod logs in as. It carries the read-only policy of
    /// `crates/github-apps/docs/openbao-policy.md` and no other.
    #[schemars(length(min = 1, max = 128))]
    pub auth_role: String,
    /// The file the pod's service-account token is read from, at each login (default
    /// `/var/run/secrets/kubernetes.io/serviceaccount/token`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 1024))]
    pub service_account_token_file: Option<String>,
}

fn default_github_apps_kv_mount() -> String {
    "secret".to_owned()
}

/// The generic signed CI report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebhookGeneric {
    /// One or two shared secrets, each at least 32 bytes: a report is accepted when its
    /// signature matches either, so a secret can be rotated. Replaces `WEBHOOK_GENERIC_SECRETS`
    /// (one variable holding one or two comma-separated secrets).
    #[schemars(length(min = 1, max = 2))]
    pub secrets: Vec<SecretRef>,
    /// Seconds the `X-Vymalo-Timestamp` may differ from the clock, either way, at least 1
    /// (default 300). Replaces `WEBHOOK_GENERIC_MAX_SKEW_SECS`.
    #[serde(default = "default_max_skew_secs")]
    #[schemars(range(min = 1))]
    pub max_skew_secs: u64,
}

fn default_max_skew_secs() -> u64 {
    300
}

/// GitHub's own `check_run` and `workflow_run` deliveries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebhookGithub {
    /// One or two secrets of the GitHub webhook, each at least 32 bytes. Replaces
    /// `WEBHOOK_GITHUB_SECRETS` (one variable holding one or two comma-separated secrets).
    #[schemars(length(min = 1, max = 2))]
    pub secrets: Vec<SecretRef>,
    /// Seconds old the signed completion time of an event may be, at least 1 (default 86400).
    /// Replaces `WEBHOOK_GITHUB_MAX_AGE_SECS`.
    #[serde(default = "default_github_max_age_secs")]
    #[schemars(range(min = 1))]
    pub max_age_secs: u64,
}

fn default_github_max_age_secs() -> u64 {
    86_400
}

/// Authentication and what a person may do (ADR 0033).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Auth {
    /// How a request says who it is from (default `proxy_header`, which changes nothing):
    /// `proxy_header` trusts the identity header oauth2-proxy sets (and `devUser`), `jwt` is an
    /// OAuth2 resource server that validates the bearer token against the issuer's keys (it
    /// needs `jwt`), `jwt_or_proxy_header` takes the token when there is one and the header when
    /// there is not (the migration, for one release), and `internal` authenticates nobody: every
    /// request is the one local user, which is why it is refused unless `server.listen` is a
    /// loopback address and refused when `server.environment` is `production` (ADR 0099 decision
    /// 6). `edge` trusts the identity the edge in front of the orchestrator stamps
    /// (`x-edge-verified`, `x-edge-sub`) on the API listener, which only the edge may reach;
    /// `jwt_or_edge` takes the token when there is one and the stamp when there is not (ADR 0119,
    /// amended by ADR 0122).
    /// A mode whose Cargo feature (`auth-jwt`, `auth-header`, `auth-edge`) is not in the build is
    /// refused.
    #[serde(default)]
    pub mode: AuthMode,
    /// The token issuer and what is read from its tokens. Required by the modes that read tokens,
    /// refused by `proxy_header`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwt: Option<Jwt>,
    /// DPoP-bound tokens (RFC 9449, ADR 0054): the orchestrator then also takes `Authorization: DPoP
    /// <token>` with a `DPoP` proof, and refuses a token that is bound to a key when it is sent as
    /// `Bearer`. Absent (the default), the `DPoP` scheme is refused and bearer tokens are exactly what
    /// they were. Only with a mode that reads tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpop: Option<AuthDpop>,
    /// How the web signs a person in by itself (ADR 0054): its public client of the issuer, served at
    /// `GET /api/public/auth` so that the web needs no configuration of its own. Absent (the default),
    /// that route is a 404 and the web keeps the edge's cookie. Needs a mode that reads tokens and
    /// `dpop`, since the web's tokens are bound to its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<AuthBrowser>,
    /// The e-mail served for requests without `X-Auth-Request-Email`. Development only: the
    /// orchestrator logs a warning, and only `auth.mode: proxy_header` takes it. Replaces
    /// `AUTH_DEV_USER`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub dev_user: Option<String>,
    /// The role of a person none of whose roles is one of `roles`: a valid token whose roles claim
    /// holds none that is defined here, or no roles claim at all, and every request of the proxy
    /// header, which carries none. It must be one of `roles`. Written `null`, nobody gets a role by
    /// default: such a person is refused (403) by everything but `GET /api/me`. Absent, it is
    /// `user` when `roles` is absent too (so that a deployment that configures nothing is as it
    /// was), and `null` when `roles` is given (a deployment that defines its roles names the
    /// default, or has none).
    #[serde(
        default,
        deserialize_with = "default_role_value",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(schema_with = "default_role_schema")]
    pub default_role: Option<Option<String>>,
    /// The signing clients (ADR 0087, decision 1): the clients of the issuer (the token's `azp`, or
    /// `client_id`) whose prompts must carry a person's envelope in the `Prompt-User-Signature` header,
    /// for example the desktop, iOS and Android clients. The orchestrator signs nothing, so **a listed
    /// client has to send the envelope**: list the web client only once it does. Each is a client id
    /// with no space, at most 64 are listed, none twice. Absent or empty (the default), no client is a
    /// signing client and nothing changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 64))]
    pub signing_clients: Vec<String>,
    /// How long the roles a person was last seen with count for an API key that follows its maker (draft ADR
    /// amendment to ADR 0083). Each call a person makes with their own credential records the roles it
    /// carried (never a call made with a key), and such a key is refused when the record is older than
    /// `maxAgeHours`. Needs `jwt.rolesClaim`: without it a deployment cannot know roles and keeps none.
    /// Absent (the default), the age is 168 hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_roles: Option<AuthFollowRoles>,
    /// What each role grants, by the name the identity provider gives the role (a group, a realm
    /// role: `auth.jwt.rolesClaim`), compared exactly. A role that is not defined here grants
    /// nothing. Absent: `user` (everything but `admin`, over one's own threads) and `admin` (also
    /// `admin`: operational, and no more access to threads than a user has, ADR 0039). Given, it
    /// replaces both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<BTreeMap<String, AuthRole>>,
}

/// How old the roles a person was last seen with may be for an API key that follows its maker
/// (`auth.followRoles`, draft ADR amendment to ADR 0083).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthFollowRoles {
    /// Hours old the last roles seen for a person may be when a key that follows them is used, 1 to 720
    /// (default 168, seven days). A key used when the record is older, or when there is none, is refused as
    /// any bad key is. The record is written at most once an hour while the roles do not change, so the age
    /// is that of the last write.
    #[serde(default = "default_follow_roles_max_age_hours")]
    #[schemars(range(min = 1, max = 720))]
    pub max_age_hours: u32,
}

/// The default of `auth.followRoles.maxAgeHours`.
pub const DEFAULT_FOLLOW_ROLES_MAX_AGE_HOURS: u32 = 168;

fn default_follow_roles_max_age_hours() -> u32 {
    DEFAULT_FOLLOW_ROLES_MAX_AGE_HOURS
}

/// How DPoP proofs are checked (`auth.dpop`, RFC 9449, ADR 0054).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthDpop {
    /// The origins the clients call this API at, for example `https://chat.example.com`: a proof's
    /// `htu` must be one of them followed by the request's path. The orchestrator sits behind a
    /// proxy and cannot rebuild the public URL itself. Each is an absolute `http(s)` origin with no
    /// path, query or fragment, and at least one is needed. In production `http://` is refused, but
    /// for `localhost`, `127.0.0.1` and `[::1]`.
    #[schemars(length(min = 1))]
    pub public_origins: Vec<String>,
    /// Seconds old a proof's `iat` may be, 1 to 600 (default 60). A proof's `jti` is remembered for
    /// this long, `futureSkewSeconds` more and one second, in the memory of the process.
    #[serde(default = "default_dpop_max_age_seconds")]
    #[schemars(range(min = 1, max = 600))]
    pub max_age_seconds: u64,
    /// Seconds a proof's `iat` may be ahead of this process's clock, 0 to 60 (default 5).
    #[serde(default = "default_dpop_future_skew_seconds")]
    #[schemars(range(min = 0, max = 60))]
    pub future_skew_seconds: u64,
}

/// The default of `auth.dpop.maxAgeSeconds`.
pub const DEFAULT_DPOP_MAX_AGE_SECONDS: u64 = 60;

/// The default of `auth.dpop.futureSkewSeconds`.
pub const DEFAULT_DPOP_FUTURE_SKEW_SECONDS: u64 = 5;

fn default_dpop_max_age_seconds() -> u64 {
    DEFAULT_DPOP_MAX_AGE_SECONDS
}

fn default_dpop_future_skew_seconds() -> u64 {
    DEFAULT_DPOP_FUTURE_SKEW_SECONDS
}

/// The web's sign-in (`auth.browser`, ADR 0054): what `GET /api/public/auth` says besides the issuer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthBrowser {
    /// The web's OAuth client id at the issuer (`auth.jwt.issuer`): a public client, so there is no
    /// secret to give. Non-empty, no space.
    #[schemars(length(min = 1))]
    pub client_id: String,
    /// The scope the web asks for: scope tokens separated by single spaces (default
    /// `openid email profile offline_access`).
    #[serde(default = "default_browser_scope")]
    #[schemars(length(min = 1))]
    pub scope: String,
}

/// The default of `auth.browser.scope`.
pub const DEFAULT_BROWSER_SCOPE: &str = "openid email profile offline_access";

fn default_browser_scope() -> String {
    DEFAULT_BROWSER_SCOPE.to_owned()
}

/// `Some(None)` for `defaultRole: null`, `Some(Some(name))` for a name; `None` (absent) is the
/// serde default. `Option<Option<T>>` alone reads `null` as absent.
fn default_role_value<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

/// The schema of `auth.defaultRole`: a non-empty text, or `null`, which is a value here (nobody
/// gets a role by default) and so is kept when the schema is tidied (`x-null-is-a-value`).
fn default_role_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "description": "The role of a person none of whose roles is one of `roles`; `null` for no default role.",
        "type": ["string", "null"],
        "minLength": 1,
        "x-null-is-a-value": true
    })
}

/// What a role grants (ADR 0033).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthRole {
    /// The permissions the role holds. Empty: the role is known and grants nothing.
    pub permissions: Vec<AuthPermission>,
    /// How far `thread.read`, `artifact.read` and `thread.write` reach: `own`, the person's own
    /// threads, which is the default and the only scope there is. `any` is refused: no role reads
    /// or acts on another person's thread (ADR 0039); share the thread instead. The key is kept
    /// for `version: 1` files. Only with a role that holds one of those three.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<AuthScopes>,
    /// The agents `agent.read` and `agent.invoke` are about: agent ids, or `"*"` for every agent
    /// (default `["*"]`). An id that no agent has matches nothing. Only with a role that holds
    /// one of those two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents: Option<Vec<String>>,
    /// The highest access tier a person with this role may pick for a message (ADR 0061,
    /// `access-tier/v1`): `plan`, `edits`, `auto` or `bypass`, in that order of how much the agent
    /// does alone. A ceiling, not a permission; a message that names none is sent under the highest
    /// tier of the agent that is not above the lower of its default and the cap. Absent (the
    /// default): no cap. For an agent, a person with several roles has the highest cap of the
    /// roles that let them invoke it, and one of those roles without a cap leaves them none. Only
    /// with a role that holds `agent.invoke`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tier: Option<AuthTier>,
    /// The highest network tier a person with this role may pick for a message (ADR 0062,
    /// `network-tier/v1`): `offline`, `allow-list` or `open`, in that order of how much network the
    /// agent may use. The rules are those of `maxTier`: a ceiling, not a permission; absent (the
    /// default), no cap; only with a role that holds `agent.invoke`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_network_tier: Option<AuthNetworkTier>,
    /// The models of `modelRelay` a person with this role may use, by id (default: all). An agent that
    /// takes its model from the relay is offered these alone for the person's messages. A person with
    /// several roles has the models of every role that lets them invoke the agent. An id that
    /// `modelRelay.models` does not list is refused. Only with a role that holds `agent.invoke`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
}

/// A network tier, as `auth.roles.<role>.maxNetworkTier` writes it (ADR 0062). The names are the
/// extension's (`docs/api/network-tier-v1.md`); the application maps them to its own closed enum.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum AuthNetworkTier {
    /// Only the agent's own channels.
    Offline,
    /// The hosts of the agent's deployment's list too.
    AllowList,
    /// The public internet as the agent's deployment allows it.
    Open,
}

/// An access tier, as `auth.roles.<role>.maxTier` writes it (ADR 0061). The names are the
/// extension's (`docs/api/access-tier-v1.md`); the application maps them to its own closed enum.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum AuthTier {
    /// Read and propose.
    Plan,
    /// Change files, commit, push branches, open pull requests.
    Edits,
    /// Everything the agent does as the normal course of its work.
    Auto,
    /// Never asks for permission.
    Bypass,
}

/// A permission of a role. The names are the platform's
/// (`another-agentic-platform` `docs/architecture/08-security.md`, section 52).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum AuthPermission {
    /// See an agent in the list and read its card.
    #[serde(rename = "agent.read")]
    AgentRead,
    /// Start a thread on an agent, or send it a message.
    #[serde(rename = "agent.invoke")]
    AgentInvoke,
    /// Read threads: the thread, its log and stream, its export, its branches.
    #[serde(rename = "thread.read")]
    ThreadRead,
    /// Act on threads: start one, send, answer, cancel, rename, describe, fork.
    #[serde(rename = "thread.write")]
    ThreadWrite,
    /// Download the files of the threads the person may read.
    #[serde(rename = "artifact.read")]
    ArtifactRead,
    /// Set, widen, narrow or make a new link for the visibility of one's own thread (ADR 0040).
    /// It takes no scope. Taking a link down is not gated by it: the owner can always revoke.
    #[serde(rename = "thread.share")]
    ThreadShare,
    /// Delete one's own thread: it is erased with its edits and its files (ADR 0043). It takes no
    /// scope and does not need `thread.write`. A role that lists its permissions does not get it by
    /// itself.
    #[serde(rename = "thread.delete")]
    ThreadDelete,
    /// Operational and content-free (ADR 0039): it reaches no person's thread, file or listing.
    /// It names what an endpoint that shows an operator no content may be used by.
    #[serde(rename = "admin")]
    Admin,
    /// Add, edit, authorize and re-key an MCP server of one's own (ADR 0046). It takes no scope
    /// and **no role holds it unless the file lists it: `admin` does not imply it**. Listing, attaching
    /// and removing one's own servers are not gated by it. Only has an effect with
    /// `userToolServers.enabled`.
    #[serde(rename = "tools.user.add")]
    ToolsUserAdd,
    /// Share a prompt of one's own with roles (ADR 0070): any write of a prompt whose result is
    /// shared. It takes no scope and **no role holds it unless the file lists it: `admin` does not
    /// imply it**. Saving, rendering, unsharing and deleting one's own prompts are not gated by it.
    #[serde(rename = "prompts.share")]
    PromptsShare,
    /// Start and complete the link of one's own external account, today GitHub (ADR 0064). It takes
    /// no scope and **no role holds it unless the file lists it: `admin` does not imply it**.
    /// Reading one's link and unlinking are not gated by it.
    #[serde(rename = "account.link")]
    AccountLink,
    /// Erase one's own account (ADR 0098). It takes no scope and **no role holds it unless the file lists it:
    /// `admin` does not imply it**. It never reaches another person's account.
    #[serde(rename = "account.delete")]
    AccountDelete,
    /// Make an API key of one's own (ADR 0083, `ApiKeyCreate`). It takes no scope and **no role holds it unless
    /// the file lists it: `admin` does not imply it**. Listing and revoking one's own keys are not gated by it.
    #[serde(rename = "apikey.create")]
    ApiKeyCreate,
    /// Use the kill switch (issue #295): block a person, lift a block and list the blocks. It takes no scope and
    /// **no role holds it unless the file lists it**. It gives nothing else of what `admin` gives; `admin` may
    /// use the switch without it. Only has an effect with `killSwitch`.
    #[serde(rename = "person.block")]
    PersonBlock,
}

impl AuthPermission {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            AuthPermission::AgentRead => "agent.read",
            AuthPermission::AgentInvoke => "agent.invoke",
            AuthPermission::ThreadRead => "thread.read",
            AuthPermission::ThreadWrite => "thread.write",
            AuthPermission::ThreadShare => "thread.share",
            AuthPermission::ThreadDelete => "thread.delete",
            AuthPermission::ArtifactRead => "artifact.read",
            AuthPermission::Admin => "admin",
            AuthPermission::ToolsUserAdd => "tools.user.add",
            AuthPermission::PromptsShare => "prompts.share",
            AuthPermission::AccountLink => "account.link",
            AuthPermission::AccountDelete => "account.delete",
            AuthPermission::ApiKeyCreate => "apikey.create",
            AuthPermission::PersonBlock => "person.block",
        }
    }
}

/// How far a permission over threads reaches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuthScope {
    /// The threads the person owns: the only scope there is.
    #[default]
    Own,
    /// Everyone's threads. **Refused by the file's rules** (ADR 0039): it is read only so that the
    /// error can name the key and the decision, instead of a type error that says nothing.
    Any,
}

/// The `scope` of a role: one scope for everything, or one for reading and one for writing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum AuthScopes {
    /// `own`, for reading and for writing alike (`any` is refused, ADR 0039).
    Both(AuthScope),
    /// `{ read: own, write: own }`, each member defaulting to `own` (`any` is refused, ADR 0039).
    Split(SplitScope),
}

/// A scope for reading (`thread.read`, `artifact.read`) and one for writing (`thread.write`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SplitScope {
    /// How far reading reaches (default `own`).
    #[serde(default)]
    pub read: AuthScope,
    /// How far acting reaches (default `own`).
    #[serde(default)]
    pub write: AuthScope,
}

impl AuthScopes {
    /// The scope of reading and the scope of writing.
    pub fn read_write(&self) -> (AuthScope, AuthScope) {
        match self {
            AuthScopes::Both(scope) => (*scope, *scope),
            AuthScopes::Split(split) => (split.read, split.write),
        }
    }
}

/// How a request says who it is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    /// The identity header oauth2-proxy sets after the login. Trustworthy only behind a proxy
    /// that strips client-supplied copies; refused when `server.environment` is `production`.
    #[default]
    ProxyHeader,
    /// An OAuth2 resource server: only a bearer token that validates is an identity.
    Jwt,
    /// A request with a bearer token is the token's (and a bad token is never reconsidered as the
    /// header); a request without one is the identity header's. For the one release of migration.
    JwtOrProxyHeader,
    /// **No authenticator at all**: every request is the one local user
    /// (`local@localhost`), whatever it carries ([ADR 0099] decision 6, the local profile).
    /// Refused unless `server.listen` is a loopback address, and refused when
    /// `server.environment` is `production`: the loopback listener is the only unauthenticated
    /// one this process serves.
    ///
    /// [ADR 0099]: ../../../../docs/architecture/09-architecture-decisions.md
    Internal,
    /// The identity the edge stamps on a request it verified (ADR 0119). A request with no stamp is a
    /// 401. The process cannot tell who sent a stamp: only the edge's pods may reach the API listener
    /// (the deployment's network policy), and the agents call `server.agentListener` (ADR 0122).
    /// Off by default: no other mode reads a stamp.
    Edge,
    /// A request with a bearer token is the token's, and a bad token is never reconsidered as a
    /// stamp; a request without one is the edge's. For a deployment whose other callers still send
    /// tokens (ADR 0119). Both name a person by the identity provider's `sub`, so `auth.jwt.userClaim`
    /// must be `sub`.
    JwtOrEdge,
}

impl AuthMode {
    /// The name used in the file.
    pub const fn as_str(self) -> &'static str {
        match self {
            AuthMode::ProxyHeader => "proxy_header",
            AuthMode::Jwt => "jwt",
            AuthMode::JwtOrProxyHeader => "jwt_or_proxy_header",
            AuthMode::Internal => "internal",
            AuthMode::Edge => "edge",
            AuthMode::JwtOrEdge => "jwt_or_edge",
        }
    }

    /// Whether this mode reads bearer tokens (it needs `auth.jwt` and the feature `auth-jwt`).
    pub const fn reads_tokens(self) -> bool {
        matches!(
            self,
            AuthMode::Jwt | AuthMode::JwtOrProxyHeader | AuthMode::JwtOrEdge
        )
    }

    /// Whether this mode reads the edge's stamp (it needs the feature `auth-edge`).
    pub const fn reads_edge(self) -> bool {
        matches!(self, AuthMode::Edge | AuthMode::JwtOrEdge)
    }

    /// Whether this mode reads the identity header (it needs the feature `auth-header`).
    pub const fn reads_header(self) -> bool {
        matches!(self, AuthMode::ProxyHeader | AuthMode::JwtOrProxyHeader)
    }

    /// Whether this mode authenticates nobody (it needs no feature and no issuer, and only a
    /// loopback listener).
    pub const fn is_unauthenticated(self) -> bool {
        matches!(self, AuthMode::Internal)
    }
}

/// The token issuer, and what is read from its tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Jwt {
    /// The issuer: a token's `iss` must equal it exactly, and unless `jwksUrl` is set its keys
    /// are found from `<issuer>/.well-known/openid-configuration`. An `http(s)` URL with no
    /// credentials, query or fragment, for example `https://idp.example/realms/main`.
    pub issuer: String,
    /// The audiences this API accepts: one of them must be among the token's `aud`. With
    /// oauth2-proxy passing the ID token this is oauth2-proxy's client id.
    #[schemars(length(min = 1))]
    pub audiences: Vec<String>,
    /// Where the issuer's keys (a JWKS) are, when not in its discovery document: for example the
    /// issuer's in-cluster Service, while `issuer` stays its public name (`iss` is still compared
    /// with `issuer`). `https://`, or in production `http://` to a cluster-local name
    /// (`<service>.<namespace>.svc`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwks_url: Option<String>,
    /// The claim whose value is the user, and so the owner of what the person creates (default
    /// `email`, which keeps the threads that exist). Trimmed and lower-cased.
    #[serde(default = "default_user_claim")]
    #[schemars(length(min = 1))]
    pub user_claim: String,
    /// The path of the claim that holds the person's roles, with dots for the objects on the way:
    /// `realm_access.roles` (Keycloak), `groups`. None: no roles. A claim whose own name has dots
    /// (`https://example.com/roles`) is found by that name first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub roles_claim: Option<String>,
}

fn default_user_claim() -> String {
    "email".to_owned()
}

/// The default of `toolServers[].timeoutSecs`.
pub const DEFAULT_TOOL_SERVER_TIMEOUT_SECS: u64 = 120;

/// An MCP server a person may attach to a conversation (ADR 0024, `thread-tools/v1`). The orchestrator calls it for the agent and holds its credentials: they are secret references
/// and appear in no event, no API answer, no log line and no agent message. A person cannot enter
/// a URL: this list is the deployment's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolServer {
    /// The server's id: `a-z`, `0-9` and `-`, starting with a letter or a digit, 1 to 31
    /// characters, unique in the list. No `_`, so the first `__` of a relayed tool's name
    /// (`<id>__<tool>`) is the split.
    #[schemars(length(min = 1))]
    pub id: String,
    /// The name the picker and the steps show, 1 to 80 characters.
    #[schemars(length(min = 1))]
    pub name: String,
    /// What the server is for, at most 500 characters. The web shows it, and the agent is told it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The server's MCP endpoint (streamable HTTP), `http` or `https`, with a host and no user
    /// name, password, query or fragment: a credential goes in `bearer` or `headers`.
    #[schemars(length(min = 1))]
    pub url: String,
    /// The icon the web draws for the server and for its steps: a `data:` URI,
    /// `data:image/svg+xml;base64,...` (or `image/png`, `image/webp`), at most 8 KiB. An icon at a
    /// URL is never fetched (open question 38), and the icons the server itself offers are
    /// dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// A bearer token the server wants, sent as `Authorization: Bearer <value>` on the
    /// orchestrator's own requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bearer: Option<SecretRef>,
    /// Further headers the server wants: the header's name to a secret reference that holds its
    /// value. `Authorization` (use `bearer`), `Accept`, `Content-Type`, `Host`, `Mcp-Session-Id`,
    /// `Mcp-Protocol-Version` and `Last-Event-ID` are refused.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, SecretRef>,
    /// An allow-list of the server's own tool names to relay (default: every tool whose name the
    /// relay can expose: `a-z`, `A-Z`, `0-9`, `_` and `-`, not starting with `_`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub tools: Option<Vec<String>>,
    /// The ids of the agents the server may be attached for (default: every agent). A thread
    /// whose agent is not listed cannot attach it (422).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub agents: Option<Vec<String>>,
    /// The ids of the agents whose new threads start with the server attached (default: none). The
    /// person can detach it like any server they attached. Each agent must be one `agents` allows.
    /// `["*"]` means every agent, those a platform registry adds later included, still only the
    /// ones `agents` allows; `*` stands alone, never beside an id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub default_for: Option<Vec<String>>,
    /// Seconds one call may take, 1 to 600 (default 120).
    #[serde(default = "default_tool_server_timeout_secs")]
    #[schemars(range(min = 1, max = 600))]
    pub timeout_secs: u64,
    /// The MCP revision the server speaks, which decides how a session opens: `legacy` (the default) opens with
    /// `initialize`, `2026-07-28` with `server/discover` and no fallback. A server that speaks only `2026-07-28`
    /// refuses `initialize`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<ToolServerProtocol>,
    /// Sign every request to the server, in place of a bearer (ADR 0080,
    /// `docs/api/signed-tool-requests-v1.md`): each HTTP request carries one header that binds it to its
    /// thread and the thread's owner. Refused together with `bearer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing: Option<ToolServerSigning>,
    /// Send every request with the person's stamp in place of a credential (default false): the headers
    /// `x-edge-verified`, `x-edge-sub`, `x-account-id`, `x-edge-kind: orchestrator` and `x-edge-agent`,
    /// for the thread's owner and the agent that calls. For a server on the deployment's own network that
    /// reads the edge's stamp: **whoever reaches such a server can write one**, so its network policy must
    /// admit the edge and the orchestrator alone. Such a server has one address per cloud agent: `url` with
    /// one more path segment, which the agent's own form holds (`toolBindings`). It is not attached to a
    /// thread, so it is listed in `cloudAgents.toolServers` and has neither `agents` nor `defaultFor`. Never
    /// sent in a thread somebody else has written in (a GitHub delivery, say). Refused together with
    /// `bearer` and `signing`, and unless `auth.mode` is `edge` or `jwt_or_edge`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub person_stamp: bool,
}

fn default_tool_server_timeout_secs() -> u64 {
    DEFAULT_TOOL_SERVER_TIMEOUT_SECS
}

/// The MCP revision a tool server speaks (`toolServers[].protocol`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ToolServerProtocol {
    /// The handshake of every revision before `2026-07-28`: `initialize`.
    #[serde(rename = "legacy")]
    Legacy,
    /// MCP `2026-07-28`: `server/discover`, and every request carries its own protocol version.
    #[serde(rename = "2026-07-28")]
    V2026_07_28,
}

/// The default of `toolServers[].signing.ttlSecs`.
pub const DEFAULT_TOOL_SIGNING_TTL_SECS: u64 = 30;

/// The longest `toolServers[].signing.ttlSecs`, and the longest an object of the contract lives.
pub const MAX_TOOL_SIGNING_TTL_SECS: u64 = 60;

/// How the requests to one tool server are signed (ADR 0080).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolServerSigning {
    /// The Ed25519 private key the requests are signed with, a PKCS#8 PEM block (`openssl genpkey -algorithm
    /// ed25519`), by reference. One key for one server: the server pins its public half.
    pub key: SecretRef,
    /// The name the tool server calls itself, 1 to 256 characters of one line: the `aud` of every signed
    /// request, compared by exact string equality. By convention the URL of its MCP endpoint.
    #[schemars(length(min = 1, max = 256))]
    pub audience: String,
    /// Seconds a signed request lives, 1 to 60 (default 30).
    #[serde(default = "default_tool_signing_ttl_secs")]
    #[schemars(range(min = 1, max = 60))]
    pub ttl_secs: u64,
    /// Give each cloud agent an address of its own on the server (default false): `url` with one more path
    /// segment, which the agent's own form holds (`toolBindings`). The signature names the person and not the
    /// agent, so the server cannot tell who chose the address: its tools are served **only in the chats of the
    /// agent's own creator**, and never in a thread somebody else has written in. Such a server is not attached
    /// to a thread, so it is listed in `cloudAgents.toolServers` and has neither `agents` nor `defaultFor`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_agent: bool,
}

impl ToolServer {
    /// Whether each cloud agent has an address of its own on the server.
    #[must_use]
    pub fn per_agent(&self) -> bool {
        self.person_stamp || self.signing.as_ref().is_some_and(|s| s.per_agent)
    }
}

fn default_tool_signing_ttl_secs() -> u64 {
    DEFAULT_TOOL_SIGNING_TTL_SECS
}
