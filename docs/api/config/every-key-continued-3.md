# The orchestrator's configuration file: Every key (continued)

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

  ```yaml [orchestrator.yaml]
  auth:
    roles:
      chat-only: { permissions: [agent.read, agent.invoke, thread.read, thread.write], agents: [chat], maxTier: auto }
  ```
- **Several roles** are unioned, each judged alone: a person with a role that holds `thread.read` and another that holds
  `agent.invoke` for `coder` has both, and may invoke `coder` and no other agent (a role's `agents` limit only the agent
  permissions that role holds).
- **Rules** (exit 78, each naming its key): a `maxTier` that is not one of the four tiers, or on a role that does not hold `agent.invoke` (`auth.roles.<role>.maxTier`);
  `auth.defaultRole` is one of the roles; a role name has no space around
  it; no permission is listed twice; a `scope` or `agents` that its role would ignore is an error, `scope: any` is an error naming
  the ADR (`auth.roles.<role>.scope: any is refused: reading or acting on another person's thread is not a permission (ADR 0039); share the thread instead`;
  `.scope.read` and `.scope.write` for the split form), and so is an empty
  `agents`; `auth.roles: {}` is an error (leave the key out for the built-ins). An agent id that no agent has matches
  nothing (the roles are read before the agents are). A `role` of the MCP tokens file that `auth.roles` does not define
  is exit 78 too: a typo would otherwise hand the token the default role.
- **A stream ends at the shortest of its token, an hour and the deployment's lifetime**: an AG-UI connect or run stream is
  ended at the token's `exp` plus 60 s, at most an hour, and at most the lifetime (60 s by default, `ApiConfig::sse_lifetime`,
  the contract's own and not a key of this file: [ADR 0082](../../architecture/09-architecture-decisions.md));
  the client reopens it with `Last-Event-ID`. A credential that does not run out (the proxy header, an MCP token) is bounded by
  the lifetime like any other: no stream is unbounded.
- **The proxy header** carries no roles, so every request of `auth.mode: proxy_header` has the default role: with the
  built-ins, everybody is a `user`, as before roles existed. To have an administrator in that mode, name `admin` the
  default role (everybody is one: for one person on a local machine, and it adds nothing to what a user reads) or use `jwt`.

### Variables that are not keys

| Variable | Why it has no key |
|---|---|
| `ORCH_CONFIG_FILE` | Names the file (also `--config`). Kept for good. Unset in the transition release: the environment alone configures the process, as today |
| `RUST_LOG` | The log filter of `tracing-subscriber` (`EnvFilter`), read before anything else; the standard way to change verbosity of one process. Unset: `info,rmcp=off`. **`rmcp=off` is added to a value that does not name `rmcp`** (`RUST_LOG=info` runs as `info,rmcp=off`): `rmcp`, the MCP library, logs what the servers it talks to say and the URL of a failed request, so an operator who wants its lines names it (`info,rmcp=warn`) ([`orch-log-filter`](../../../orchestrator/crates/log-filter/README.md)). Kept for good |
| `HOSTNAME` | Set by the container runtime; only the first part of `server.instanceId`'s default. Kept |
| the `tokenEnv` names of the agents file and of the MCP tokens file (`CODER_A2A_TOKEN`, `MCP_TOKEN_<NAME>`, …) | Not the orchestrator's variables: those files name them, and already hold references, not values. Unchanged |

**Process overrides.** `ORCH_ROLE` and `ORCH_INSTANCE_ID` (and their flags `--role`, `--instance-id`) stay after the
deprecation: they describe one process, not the deployment, and a control plane and its workers share one file. They
win over the file and log at `info`, not `warn`.

**Inventory** (verified 2026-10-02 at `9dddfc1` against `orchestrator/bin/orchestrator/src/config.rs`, now `config/args.rs`; every
`#[arg(env = …)]` and `logging.rs`). The code declares 52 variables as flags with an environment fallback (one of them,
`HOSTNAME`, hidden). `EnvFilter` reads `RUST_LOG`. That makes 53 names. 51 map to a key above; `HOSTNAME` and `RUST_LOG`
do not. No other crate of `orchestrator/` reads the environment outside tests and test helpers.

## `GET /api/config`

**Built (PR S18, 2026-10-02); the web reads it (PR S19, 2026-10-02).** The public subset of the configuration, for the web.

```http [GET /api/config]
GET /api/config
→ 200 application/json
{ "search": { "maxQueryLength": 200, "maxTerms": 8 },
  "prompts": { "limit": 100, "maxVariables": 8, "maxBodyBytes": 16384, "maxRenderedBytes": 32768 },
  "userToolServers": { "enabled": true },
  "ui": { "showDescriptions": true,
          "languages": ["en-GB", "fr-FR", "gsw-CH", "fur-IT"],
          "history": { "initialTurns": 12, "pageTurns": 20, "maxTurns": 100, "projection": 2, "windowed": true } } }
```

- The body is `{ "ui": { … } }`, `search` and `prompts`: every key of the `ui` section, with its effective value (defaults filled in).
  Nothing else of the file is ever in it. The `ui` section's Rust type has no secret field, and a test asserts that its
  schema has no secret reference, so a secret cannot be added to it by mistake.
- `search` is **not configuration**: it is the capability of the build ([ADR 0068](../../architecture/09-architecture-decisions.md), [ADR 0067](../../architecture/09-architecture-decisions.md) rule 3). Its presence says this orchestrator serves `searchThreads`
  ([`thread-search-v1.md`](../thread-search-v1.md)); an older one leaves it out and a client then offers no search box. `maxQueryLength` and `maxTerms` are what the server enforces.
- `prompts` is **not configuration either**: it is the capability of the build ([ADR 0070](../../architecture/09-architecture-decisions.md)). Its presence says this orchestrator serves the prompt library
  ([`prompts-v1.md`](../prompts-v1.md)); an older one leaves it out and a client then offers no library. There is no switch to turn it off. `limit` (prompts per person and per page), `maxVariables`,
  `maxBodyBytes` and `maxRenderedBytes` are what the server enforces.
- `userToolServers` is the file's [`userToolServers.enabled`](usertoolservers.md#usertoolservers), as the one member `enabled`. It is always there and is `true` or `false`.
  When it is `false`, every `/api/user-tool-servers` route is a 404 and a client draws no "My tool servers" screen. A server that does not send the member is older than the member: read it as unknown, not as off.
  The permission to add a server is still `tools.user.add` in [`GET /api/me`](roles-and-permissions.md#roles-and-permissions).
- `windows` is **not configuration either**, and is **absent** unless this process serves the window tools ([ADR 0092](../../architecture/09-architecture-decisions.md) decision 8,
  [`windows-v1.md`](../windows-v1.md)): `{ "adapters": ["fake"] }`, the adapters it has. Today the only one is `fake`, in a build with the Cargo feature `window-fake` (off in the image that ships), so a
  client draws no window feature where the member is missing. It has no key in the file.
- **Behind the identity layer**, like every `/api/*` route (401 without an identity, fail closed). The web asks for it
  after the edge has let the browser in, and nothing in it is needed before that.
- `ui.history` is the one key that can be **absent**: it is served only by a process that serves the history route
  ([`history.md`](../history.md), [ADR 0059](../../architecture/09-architecture-decisions.md)), so its
  presence is the capability and an orchestrator without it (older, or with no AG-UI surface, or a worker) leaves it out. Its
  `projection` is the version of the frames this build writes and `maxTurns` is `server.history.maxTurns`, the largest page the server accepts: neither is a key of `ui.history`.
- `ui.languages` is the list the web offers as the interface's languages ([ADR 0085](../../architecture/09-architecture-decisions.md), [`locale-v1.md`](../locale-v1.md)):
  the deployment's own, validated as BCP 47 tags at startup (a malformed, empty, duplicated or over-long list is refused, exit 78),
  defaulting to `en-GB`, `fr-FR`, `gsw-CH` and `fur-IT`. The web draws a picker for exactly these and sends the tag a person
  picks; a client that does not know the key offers no picker and sends the tag of the page it draws, as it always did.
- It changes only when the process restarts. The web treats a missing key as its default and ignores a key it does not
  know, so the section grows additively; a key is never renamed or retyped in `version: 1`.
- It is `getConfig` in [`chat.cstack`](../../../orchestrator/schema/chat.cstack), served by the resource API of every role that serves routes.
  The contract test of the API checks it (200 with exactly `{ "search": …, "ui": … }`, 401 without an identity). A deployment with no
  `ui` section serves the defaults.
</content>
</invoke>
