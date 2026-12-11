# The orchestrator's configuration file: agents

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `agents`

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `agents.file` | path; required unless `agents.registry.url` is set | `AGENTS_FILE` | now. The file's format (`{id, name, aliases?, transport?, cardUrl?, tokenEnv?, agent?, gate?}`) gains `aliases`, a list of other names of the agent ([ADR 0049](../../architecture/09-architecture-decisions.md)); a file without it is read as before |
| `agents.file`: `wire` of an `a2a` entry | `compact` (default) or `a2a` | — | now (ADR 0126). `compact` calls an agent of ours on the compact signed wire. The call is signed with the orchestrator's own leaf (see [`leaf`](#leaf)). Every call carries the person's stamp: `caller` (`sub`, `device`, `kind` as the edge stamped them), `thread` and `iat`, and the person's signed prompt as `envelope`. A `compact` agent takes no `tokenEnv`: startup refuses the pair, and a process with no `leaf` sends it nothing. `a2a` is standard A2A with an optional bearer, for an agent that is not ours. A person who did not come through the edge has `device: ""` and `kind: "unknown"`; the agent's check needs only `sub`. |
| `agents.localConcurrency` | ≥ 1, `4`; a build without the feature `agent-local` refuses the key (78) | `AGENT_LOCAL_CONCURRENCY` | now |
| `agents.registry.url` | `http(s)` URL without credentials; a build without `registry-platform` refuses it (78). **Who may use an agent it lists is the item's `audience`, not `agents.file` or a role's `agents` alone** ([ADR 0045](../../architecture/09-architecture-decisions.md), [who may use a platform agent](roles-and-permissions.md#who-may-use-a-platform-agent)): an item with none is for administrators only | `AGENT_REGISTRY_URL` | now. Chart: `orchestrator.agents.registry.url` |
| `agents.registry.token` | **secret**, none | `AGENT_REGISTRY_TOKEN` | now. Chart: `orchestrator.agents.registry.tokenProperty`, the AWS property mounted as a `{ file }` |
| `agents.registry.agentToken` | **secret**, none | `AGENT_REGISTRY_AGENT_TOKEN` | now |
| `agents.registry.timeoutSecs` | 1 to 60, `3` | `AGENT_REGISTRY_TIMEOUT_SECS` | now |
| `agents.registry.maxAgeSecs` | 1 to 3600, `60` | `AGENT_REGISTRY_MAX_AGE_SECS` | now |
| `agents.sleep.wakeTimeoutSecs` | 1 to 300, absent by default and then the deployment never wakes an agent; how long a dispatch waits for a sleeping agent before the thread fails with a readable message ([ADR 0096](../../architecture/09-architecture-decisions.md)) | — | proposed |

### `gate`

The deployment's layer of the verification gate ([ADR 0018](../../architecture/09-architecture-decisions.md)),
with the same member names as an agent entry's `gate` in the agents file, plus the keys only a deployment has.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `gate.require` | list of `ci`, `agent-checks`, `verifier`; `[]` | `ORCH_GATE` | now |
| `gate.maxAttempts` | 1 to the cap, `3` | `ORCH_MAX_ATTEMPTS` | now |
| `gate.maxAttemptsCap` | 1 to 100, `10` | `ORCH_MAX_ATTEMPTS_CAP` | now |
| `gate.verifier` | an agent id, none | `ORCH_VERIFIER` | now |
| `gate.verifierTimeoutSecs` | ≥ 1, `1800` | `ORCH_VERIFIER_TIMEOUT_SECS` | now |
| `gate.verifierWatchSecs` | ≥ 1, `5` | `ORCH_VERIFIER_WATCH_SECS` | now |
| `gate.ci.required` | list of check names, `[]` | `ORCH_CI_REQUIRED` | now |
| `gate.ci.timeoutSecs` | ≥ 1, `3600` | `ORCH_CI_TIMEOUT_SECS` | now |

### `leaf`

The orchestrator's own signing leaf ([ADR 0126](../../architecture/09-architecture-decisions.md), adam-rs ADR 0110) is a certificate of
kind `orchestrator`. The process makes the key in memory at start and renews it at two thirds of each leaf's life, with a new key each
time. It never writes the key to a file or to the environment, and nothing logs it. The process also becomes undumpable at start
(`PR_SET_DUMPABLE` 0 on Linux). **Absent is `none`**: nothing is signed and readiness depends on no leaf.

With a source, `GET /readyz` is `503` until the first leaf arrives and after the last one ended. `/healthz` does not change. The leaf
signs each utility model call (`tasks`) on the compact signed wire. A task with no leaf sends nothing, and the process logs a warning at
start. A key of another source is a startup error (exit 78), never ignored. There is no variable.

| Key | Type, default | When |
|---|---|---|
| `leaf.source` | `none` (default), `issuer` or `files` | `issuer` asks the deployment's identity provider (a certificate request and the pod's projected service-account token, `leaf/v1`); `files` reads a PEM chain and a PKCS#8 key, for tests and for operators with their own tooling |
| `leaf.issuerUrl` | `issuer`, required: an absolute `http` or `https` URL with a host, and no user name, password, query or fragment | the identity provider's in-cluster address |
| `leaf.issuerAudience` | `issuer`, `another-idp` | the identity provider's name, the audience of the projected token |
| `leaf.tokenPath` | `issuer`, `/var/run/secrets/another/issuer/token` | where the kubelet projects the token; read at every request because the kubelet rotates it |
| `leaf.chainFile`, `leaf.keyFile` | `files`, both required | a PEM chain with the leaf first, and the leaf's PKCS#8 key |

In the Helm chart, `orchestrator.leaf.enabled` writes `leaf.source: issuer`. It projects the token (600 seconds, audience
`orchestrator.leaf.audience`) at the default `tokenPath`. The pods run as their own service account (`orchestrator.serviceAccount`). The
identity provider's allow-list names `<namespace>/<service account>` ([chart page](../../../deploy/chart/leaf.md)).

### `steps`, `asks`, `models`, `tasks`, `ui`

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `steps.recordToolIo` | boolean, `true` | `ORCH_STEPS_RECORD_IO` (which also takes `1`/`0`, `yes`/`no`, `on`/`off`; the file takes YAML's `true`/`false` only) | now. The bounds (4 KiB, 8 KiB, 2 MiB per job) stay the core's constants ([ADR 0030](../../architecture/09-architecture-decisions.md)); they are not keys |
| `asks.maxDepth` | 1 to 4, `2`; the addressed agent's ask is depth 1, so with the default an asked agent may ask once more and that one cannot ask | `ORCH_ASK_MAX_DEPTH` | now ([`ask_agent`](../thread-tools-v1/ask-agent.md#ask_agent), owner decision 6 of plan 11) |
| `asks.maxPerJob` | 1 to 64, `16`; the asks of one job, those that ended included | `ORCH_ASK_MAX_PER_JOB` | now |
| `asks.maxRunning` | 1 to 16, `4`; the asks of one thread that may run at once | `ORCH_ASK_MAX_RUNNING` | now |
| `asks.timeoutSecs` | 10 to 7200, `1800`; an ask that runs this long ends `timed_out` and its asked agent is told to stop. A call may ask for less (`timeout_secs`), never for more | `ORCH_ASK_TIMEOUT_SECS` | now |
| `models.endpoints.<name>.baseUrl` | `http(s)` URL up to, not including, `/responses`: the model gateway (`/openai/v1`; each call is signed in process with the orchestrator's own leaf, see [`leaf`](#leaf)), as text or read from `{ env: NAME }` or `{ file: PATH }` (checked after it is read); a name is a slug (`a-z`, `0-9`, `-`, 1 to 32 characters) | `ORCH_MODEL_BASE_URL` (endpoint `default`) | now: **several endpoints** |
| `models.endpoints.<name>.apiKey` | **removed** (ADR 0123): the orchestrator holds no model key | `ORCH_MODEL_API_KEY` is refused at load | removed. A configuration that still names it, or the variable, is exit 78 with a message that says so |
| `models.endpoints.<name>.timeoutSecs` | ≥ 1, `20`; the longest one try of a task at this endpoint may take | `ORCH_MODEL_TIMEOUT_SECS` (endpoint `default`) | now |
| `models.endpoints.<name>.reasoningEffort` | `none`, `minimal`, `low`, `medium`, `high`, `xhigh` or `max`; absent by default | — | now. Sent as `reasoning.effort` on every call to the endpoint. Absent: the call has no `reasoning` member and the model's own default applies. `none` is for a model that thinks unless told not to: a title has 32 tokens, which a thinking model spends before it writes a word. The gateway refuses a level its catalogue entry for the model does not list. An image older than this key refuses it (exit 78), so write it only for an image that reads it |
| `tasks.title.endpoint` | an endpoint name (required with `tasks.title`) | — (`default` when `ORCH_TITLE_MODEL` is used) | now. A name that is not in `models.endpoints` is exit 78. Each call carries the person's signed prompt of the thread's latest message (`Prompt-User-Signature`, `Prompt-Binding`); a thread with none makes no call ([model-injector.md](../model-injector.md), "The orchestrator's own calls") |
| `tasks.title.model` | the model's name at the endpoint (required with `tasks.title`) | `ORCH_TITLE_MODEL` | now. **No `tasks.title`, no title model: titles are off**, as with `ORCH_TITLE_MODEL` unset |
| `tasks.title.system` | `{ inline: TEXT }` or `{ file: PATH }`, 1 to 4096 bytes; default: the core's guidance ("Reply with a 3 to 6 word title for the conversation, in plain text.") | — | now. Replaces the **guidance** only: the core always adds the form of the answer, the data clause, the fence and the language line ([ADR 0035](../../architecture/09-architecture-decisions.md)) |
| `tasks.title.maxTokens` | 1 to 256, `32` | — | now |
| `tasks.title.language` | `conversation` (default) or `english`, `french`, `german`, `spanish`, `portuguese`, `italian`, `chinese`, `japanese`, `korean`, `cyrillic`, `arabic`, `hebrew`, `greek`, `devanagari`, `thai` | — | now. `conversation`: the language of the **person's** messages, found by the core and checked on the answer; a fixed language is named last and the answer is checked against **its** script |
| `tasks.description.endpoint`, `.model`, `.system`, `.maxTokens`, `.language` | as the title's; `maxTokens` 1 to 1024, `160`; default guidance: "Describe in one or two sentences what the conversation is about now: what the person wants and where it stands." | — | now. **No `tasks.description`, no descriptions**: no row, no model call |
| `tasks.description.maxChars` | 40 to 500, `300`; the cleaned answer is cut to it at a word | — | now |
| `tasks.description.recompute.minNewMessages` | ≥ 1, `4`; the messages (the person's, and the agent's final words) since the last description before a new one is asked for; fewer is **no model call** | — | now |
| `tasks.suggestions.endpoint`, `.model`, `.system`, `.maxTokens`, `.language` | as the title's; `maxTokens` 1 to 512, `200`; default guidance: "Offer up to three short next things the person could say or ask, one per line." | — | now. **No `tasks.suggestions`, no suggestions**: no row, no model call. Asked for after a job's final answer (`done` or `blocked`), at most once per job, from the **last exchange only**; the answer is at most 3 suggestions of at most 80 characters each (the core's fixed form, not a setting), logged as one `thread_suggested`, and they **fill the message box and never send** (ADR 0013, rule 7). A fork inherits none |
| `tasks.turnSummary`, `tasks.stepLabel` | names kept for later tasks | — | reserved, no PR yet: refused |
| `ui.showDescriptions` | boolean, `true`; whether the web shows a thread's description (the API returns it either way) | — | now, served by [`GET /api/config`](every-key-continued-3.md#get-apiconfig); the web reads it (PR S19) |
| `ui.languages` | a list of 1 to 32 language tags, none twice (subtags are case-insensitive); each a **language, an optional script of 4 letters and an optional region of 2 letters or 3 digits**, at most 35 bytes — the shape the picker sends, narrower than the tag a message may carry; default `en-GB`, `fr-FR`, `gsw-CH`, `fur-IT` ([ADR 0085](../../architecture/09-architecture-decisions.md)). **The interface languages this deployment offers**: the web draws a picker for exactly these, and the tag a person picks rides each message as `locale/v1`. A tag is data, not a protocol variant, so a deployment names its own list | — | now, served by [`GET /api/config`](every-key-continued-3.md#get-apiconfig); the web reads it (ANR-957). An image that does not know the key refuses it (the `ui` section is closed), and a tag outside the picker's shape is refused at startup rather than offered to nobody |
| `ui.history.initialTurns`, `.pageTurns`, `.windowed` | `initialTurns` 1 to 100, `12`: the turns the web asks for when it opens a thread; `pageTurns` 1 to 100, `20`: the turns of the first older page (each later one asks for more, up to `server.history.maxTurns`); `windowed` boolean, `true`: whether the web opens a thread from its history (the newest turns first, older ones as the person scrolls up); `false` replays the whole log as the web always did. Both counts may not exceed `server.history.maxTurns` (refused at startup) | — | now, served by [`GET /api/config`](every-key-continued-3.md#get-apiconfig) **with the build's `projection` version, and only by a process that serves the history route** (it mounts `agui` and serves routes): the presence of `ui.history` is the capability ([`history.md`](../history.md)) |
| `chat.parts` | boolean, `true`; whether a run may carry the typed parts of a message, `forwardedProps["vymalo.parts"]` ([ADR 0128](../../architecture/09-architecture-decisions.md), [`message-parts-v1.md`](../message-parts-v1.md)) | — | now. Set it to `false` to refuse parts. While `false`, a run that names a part is refused with `422 parts_unavailable` and nothing is written; a run that names none is unaffected, and an agent's input modes are listed either way. `vymalo.partLimits` is in the capabilities only when it is `true` (the default). It is not in `GET /api/config` |

### `catalog`

The public API catalogue at `/.well-known/api-catalog` ([`api-catalog.md`](../api-catalog.md), [ADR 0117](../../architecture/09-architecture-decisions.md)). The section is optional, and so is each key.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `catalog.baseUrl` | an origin: `http(s)`, a host, no path, user name, password, query or fragment; default `server.publicOrigin`, else `http://` and the address in `server.listen` (`localhost` for an unspecified one) | — | now |
| `catalog.apis` | a list of 1 to 32 APIs; default one entry, `/api`, with `status` `/healthz` and the chat API's documentation | — | now |
| `catalog.apis[].anchor`, `.title` | the API's root (an absolute URL or a `/path` on `baseUrl`; no query, no fragment; unique) and a name of 1 to 120 characters | — | now |
| `catalog.apis[].serviceDesc`, `.serviceDoc`, `.status`, `.serviceMeta` | lists of links `{ href, type, title }`; `status` needs one, and an API needs a `serviceDesc` or a `serviceDoc` | — | now. A link with an `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator` path segment, a user name, a password or a fragment is refused at startup, naming the key |
| `catalog.catalogs` | up to 16 other catalogues, absolute URLs or `/path`s on `baseUrl` | — | now |
| `catalog.maxAgeSecs` | 1 to 86400, `300` | — | now |

### `threadTools`, `mcp`, `webhooks`, `auth`, `artifacts`
