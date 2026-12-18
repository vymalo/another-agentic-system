# The orchestrator's configuration file: Roles and permissions

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### Roles and permissions

([ADR 0033](../../architecture/09-architecture-decisions.md), built by S15.)
The roles of a request are the ones its credential carries: the token's `auth.jwt.rolesClaim`, or the `role` of an
MCP token's entry. The proxy header carries none. `auth.roles` says what each role grants; a role it does not name
grants nothing (the names are compared exactly: `Admin` is not `admin`). A person none of whose roles is named gets
`auth.defaultRole`, and a person with nothing at all is refused (403) by every operation but
[`GET /api/me`](../../../orchestrator/schema/chat.cstack), which says why.

A request a person makes with their own credential also records the roles it carried. This needs `auth.jwt.rolesClaim`. An API key that follows its maker reads that record (see `auth.followRoles.maxAgeHours`). A request made with a key never records.

The first tab is what an absent `auth.roles` means (the built-in roles). The built-in `admin` is a `user` that also holds `admin`, which is
operational and gives no access to what people wrote (see below): since [ADR 0039](../../architecture/09-architecture-decisions.md)
(2026-10-03) **no role reads or acts on another person's thread**. A deployment that wants Keycloak groups to decide, and
nobody else in, writes the second:

::: code-group

```yaml [built-in roles]
auth:
  defaultRole: user
  roles:
    user:  { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read], scope: own, agents: ["*"] }
    admin: { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read, admin], scope: own, agents: ["*"] }
```

```yaml [Keycloak groups]
auth:
  jwt: { issuer: https://idp.example/realms/main, audiences: [oauth2-proxy-client-id], rolesClaim: groups }
  roles:
    chat-users:  { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read], agents: [chat, researcher] }
    chat-admins: { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read, admin], agents: ["*"] }
  # no defaultRole: a token with neither group is refused (403)
```

:::

| Permission | What it lets the person do |
|---|---|
| `agent.read` | See an agent in `GET /api/agents`, read its AG-UI capabilities, see `GET /api/registry`. Limited to the role's `agents`, and for an agent the platform's registry lists, to its [audience](#who-may-use-a-platform-agent) |
| `agent.invoke` | Start a thread on an agent, send a message to a thread on it (a fork too), mention it, attach a server for it. Limited to the role's `agents`, and for an agent the platform's registry lists, to its [audience](#who-may-use-a-platform-agent) |
| `thread.read` | Read a thread: `GET /api/threads/{id}`, its export, its branches, its AG-UI stream, and list one's own (`GET /api/threads`). Over the person's own threads |
| `thread.write` | Start a thread, send, answer, cancel, rename, describe, fork. Over the person's own threads |
| `thread.share` | Share one's own thread by a link, widen or narrow it, make a new link ([`sharing`](sharing.md#sharing), [ADR 0040](../../architecture/09-architecture-decisions.md)). It takes no scope (the only thread a person can act on is their own). **Taking a link down is not gated by it**: the owner can always revoke, so a role that loses `thread.share` never leaves a link up that its owner cannot remove. Moot while `sharing.mode` is `disabled` |
| `thread.delete` | Delete one's own thread, which **erases** it: the thread and the threads made from it by an edit, with their log, their files and their links (`DELETE /api/threads/{id}`, [ADR 0043](../../architecture/09-architecture-decisions.md)); forks are kept. It takes no scope (the only thread a person can erase is their own) and **does not need `thread.write`**: a person who may only read may still erase their own data. **A deployment that lists its roles does not get it by itself**: a role written before this permission existed has no `thread.delete` until it is added (the built-in `user` and `admin` have it, so a deployment that configures no roles needs nothing), and a person whose role lacks it is refused (403 `forbidden`) whatever the id. A deployment can withhold it on purpose, for a legal hold for instance: **the people of such a role are erased by the operator**, in the database and in the artifact store, because nothing in the application will. What stays out of reach of a delete, in any role: the A2A agent's own store of the conversation, the model provider that saw it, backups until they expire, and in a build that hosts an agent in-process the agent's journal rows for the context |
| `artifact.read` | Download the files of a thread. Over the person's own threads (it is its own permission: `thread.read` alone does not give files) |
| `admin` | **Operational and content-free** ([ADR 0039](../../architecture/09-architecture-decisions.md)): it gates nothing today beyond what `user` has, and is reserved for endpoints that show no thread content and no personal data beyond counts. It never reaches a person's thread, file or listing. `GET /api/me` lists it. **With a `signup` section it also lets an operator issue, list and revoke the invitations** of [the sign-up gate](../signup.md), and passes the gate itself so that an operator is not locked out. **With a `killSwitch` section it also lets an operator block and unblock a person** ([the kill switch](../kill-switch.md)), and passes that check too; the list shows the e-mail addresses the operator named, and no one else's data |
| `tools.user.add` | Add, edit, authorize and re-key an MCP server **of one's own** ([`userToolServers`](usertoolservers.md#usertoolservers), [ADR 0046](../../architecture/09-architecture-decisions.md)). It takes no scope (a person's servers are the person's own). **No role holds it by default: the built-in `user` and `admin` do not, and `admin` does not imply it**; a deployment lists it for the roles it chooses (in Keycloak, a client role a composite can bundle). Listing, attaching and removing one's own servers are not gated by it, so a person whose permission is taken away can still remove what they added. Only has an effect with `userToolServers.enabled`. **To grant it**, list it in the `permissions` of the role (`auth.roles.<role>.permissions: [..., tools.user.add]`; a role that lists permissions gets none by itself, and the role keeps its `scope` and `agents` for the permissions they are about); `GET /api/me` then lists it for the people who hold it. What it gates: `POST` and `PATCH` of `/api/user-tool-servers` (slice 4b) and `POST /api/user-tool-servers/{id}/authorize` (slice 4c; **not** the OAuth callback, which the person's browser reaches with no roles at all: the permission is checked when the flow begins). *Built as a permission in slice 4a, gates the routes since slice 4b* |
| `prompts.share` | Share a prompt **of one's own** with roles ([ADR 0070](../../architecture/09-architecture-decisions.md), [`prompts-v1.md`](../prompts-v1.md)): any write whose result is shared (`createPrompt` or `updatePrompt` with a non-empty `audience`). It takes no scope (a person's prompts are the person's own). **No role holds it by default: the built-in `user` and `admin` do not, and `admin` does not imply it**; a deployment lists it for the roles it chooses. Saving, reading, rendering, unsharing and deleting one's own prompts are not gated by it, so a person whose permission is taken away can still withdraw what they shared (a prompt they shared before stays shared and is frozen until they do). There is no configuration switch for the library: it is always on. `GET /api/me` lists the permission for a role that holds it |
| `account.link` | Start the link of **one's own** external account, today GitHub (`startGithubLink`, [`links`](links.md), [ADR 0064](../../architecture/09-architecture-decisions.md)). It takes no scope (a link is the person's own). **No built-in role holds it, and `admin` does not imply it**; a deployment lists it for the roles it chooses, and the chart's `user` and `admin` roles list it. Listing one's links, completing the flow one began and unlinking are not gated by it, so a person whose permission is taken away can still remove what they linked. Only has an effect with a `links` section: without one `startGithubLink` is a 403 for a person who lacks the permission and a 404 for one who holds it |
| `account.delete` | Erase **one's own** account: every thread with its files, one's own tool servers, schedules, prompts, saved teams, devices and link to GitHub, keeping only counts without a name for `account.erase.keepDays` (`deleteAccount`, [`account`](account.md), [ADR 0098](../../architecture/09-architecture-decisions.md)). It takes no scope. **No role holds it by default, the chart does not grant it, and `admin` does not imply it**; a deployment lists it for the roles it chooses. It never reaches another person's account: that is a 404, an administrator's included. Only has an effect with an `account.erase` section: without one `deleteAccount` is a 403 for a person who lacks the permission and a 404 for one who holds it |
| `apikey.create` | Make an API key **of one's own** (`createApiKey`, [`trusted-components-v1.md`](../trusted-components-v1.md#7-apikeycreate), [ADR 0083](../../architecture/09-architecture-decisions.md)). It takes no scope. **No role holds it by default, the chart does not grant it, and `admin` does not imply it**; a deployment lists it for the roles it chooses. A key holds only permissions its maker holds when it is made, never `apikey.create`, `account.delete` or `tools.user.add`. Listing and revoking one's own keys need `thread.read` only, and a key cannot do either. A key is accepted as `Authorization: Bearer ak_…` ([API keys as credentials](../api-keys.md)) |

- **Own, and nothing else** ([ADR 0039](../../architecture/09-architecture-decisions.md), which reverses owner decision 4 of
  [ADR 0033](../../architecture/09-architecture-decisions.md)). `own` is the threads the person owns (the owner is the
  e-mail, [ADR 0033](../../architecture/09-architecture-decisions.md)).
  There is no wider scope: a `scope` of `any`, for reading or for acting, is a configuration error (exit 78), so a file
  cannot grant it by accident, and `GET /api/threads?owner=` is a `400`. A person who wants another to read a thread shares
  it ([`sharing`](sharing.md#sharing): reading through a link is a second check, `thread.read` at any scope over a thread somebody shared, not a scope: **an administrator reads a shared thread only as anybody who has the link**) or sends its export. Break-glass access (a legal request, abuse) is outside the application: an
  operator with database access, under the deployment's own controls.
- **What a person gets** when a request is not theirs to make: **404** for a thread that is not theirs, whatever their roles
  (the answer for one that does not exist, so existence never leaks), **403
  `forbidden`** for a permission their roles lack (the same for every id, so it says nothing of what exists) and for an
  agent their roles do not name, **403 `no_access`** when their roles grant nothing.
- <a id="who-may-use-a-platform-agent"></a>**Who may use a platform agent** ([ADR 0045](../../architecture/09-architecture-decisions.md),
  decision 1). The agents of `AGENTS_FILE` have no audience and `agents` of the roles alone decides. For an agent the platform's registry
  (`AGENT_REGISTRY_URL`, `agent-registry/v1`) lists, a person may read (`agent.read`) or invoke (`agent.invoke`) it only when **both** hold:
  a role of theirs grants the permission over the agent's id (`agents`, as above), **and** the item's `audience` holds `"*"`, or a value
  equal, byte for byte, to one of the roles in the credential's roles claim (`auth.jwt.rolesClaim`; the roles `auth.roles` defines or not),
  **or** a role of theirs holds `admin`. An item with no `audience`, an empty one or a malformed one is for people whose roles hold `admin`
  only (fail closed): an agent just made is seen by the administrators and tried by them, until it is given an audience and somebody holds
  it. So a deployment that reads a platform registry whose items carry no `audience` shows those agents to its administrators only; and
  `agents: ["*"]` for `user` no longer shows everything the registry lists. The audience is the registry's to set and the identity
  provider's to grant (by convention `agent.use:<agent-name>`, a client role of the identity provider; it need not be a key of `auth.roles`).
  An agent whose audience leaves a person out is **not there** for them: not in `GET /api/agents`, a 404 for its capabilities and a run,
  "unknown agent" for starting a thread, a fork or a mention. A thread of their own on it stays theirs, **read-only**: they read it, and a
  message, "Stop & send", a card's action or attaching a server is a 403; cancelling a running job still works. `GET /api/me` still says the patterns of `agents`.
  **A role that holds `admin` sees and may use every platform agent, hidden ones and agents with no audience included**, still over the
  ids a role of theirs names in `agents`; `auth.defaultRole` counts, so a deployment that gives the role everybody falls back to `admin`
  makes all of them administrators here, and one that wants the contract's rule (an administrator is held to the audience too) gives no
  role `admin`. **A narrowed audience reaches the orchestrator when its registry reader's copy refreshes**: at most
  [`agents.registry.maxAgeSecs`](agents.md#agents) (default 60 s), and sooner when the registry's own `max-age` is shorter. A job already running keeps the
  agents it was given by mention (`job.mentioned`), so one mentioned before the change can still be asked until that job ends. The view of
  a shared thread names its agent (the id to every reader, the display name to a signed-in one) with no audience filter: the owner chose
  to share, and the content already shows it.
- **A cap on the access tier** ([ADR 0061](../../architecture/09-architecture-decisions.md),
  [`access-tier-v1.md`](../access-tier-v1/7-the-orchestrator-8.md#8-roles-and-the-web)). A role may carry `maxTier`, one of `plan`, `edits`, `auto`, `bypass` (in
  that order of how much an agent does alone): a message from a person whose roles allow no more than `auto` that names `bypass` is
  refused with **422** before anything is written. Absent, there is no cap: the built-in `user` and `admin` may pick any tier the agent
  honours, and a deployment that wants `bypass` to be something it opts into caps its roles. It is a ceiling and not a permission,
  so it is not listed in `permissions`, and it is refused on a role that does not hold `agent.invoke`. For one agent the cap is
  that of the roles that let the person invoke **that** agent (their `agents` name it); a role that cannot invoke it lifts nothing.
  A person with a cap who names no tier is not left to the agent's default: the message is sent under the highest tier the agent
  offers that is not above the lower of its default and the cap. `GET /api/me` says the person's cap as `maxTier` (a hint for the
  screen, over the roles that hold `agent.invoke` at all, absent when there is none):
