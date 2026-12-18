# A2A extensions: the index

Every A2A extension this system defines, in one table, and the rules they share. **Start here** to find out what an agent can list in its card and what the orchestrator then does for it. An agent that lists
none of them is a plain A2A agent and works, which is the point: kagent, or any other, is reached with none of these.

An extension is optional, capability-detected from the agent's live card, never cached, fail closed, and removable without breaking plain A2A
([ADR 0008](../architecture/09-architecture-decisions.md), invariant 2). Its URI is `https://agents.vymalo.com/a2a/extensions/<name>/v1`
(decided 2026-10-01); a breaking change is a `v2` URI and a new page, never an edit. The owner's own words for the next three on 2026-10-11:
"We should have more concepts like that [thread-tools/v1] too. E.g for the permission tier, the networking tier or even the raw model and OpenAI compatible server configuration."

## The table

"Defined by" is who writes the contract and serves what it needs; "used by" is who lists it in a card. Statuses are the pages' own: read the page before relying on one.

Each status starts with an icon and a word, as in [the legend](README.md#status-icons), and the text after it is unchanged. The contract page a row links starts its `Status` line with the same icon and word (A2UI: the line under
its heading in [`agui.md`](agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui)), and so does the page's row in [`README.md`](README.md); `tools/docs-check` fails when a copy differs from this table, so change them together. Here the three that carry a judgement mean:

- ✅ built: every side named is built, and a `dev/` scenario ran it against the pinned real agent image (a scripted model is fine);
- 🧪 experimental: every side is built, but the halves have met only mocks;
- ⚠️ partial: a side or part is missing.

🚧 planned is nothing built, or the orchestrator's side not yet wired (prompt statement: the orchestrator never activates the URI); ➖ retired is a contract that is no longer detected.

| Extension | URI suffix | Status | Defined by, served by | Used by | What it is for | Contract, decided in |
|---|---|---|---|---|---|---|
| **UI catalog** | `ui-catalog/v1` | ➖ retired · accepted 2026-10-01; built (orchestrator, web); **retired by `ui-catalog/v2` at the A2UI v1.0 cutover (2026-11-20)**, and no longer detected | the orchestrator | agents that draw forms and cards | Tells an agent which components the web can draw (the catalog and its digest), so it answers with surfaces the web accepts. | [`ui-catalog-v1.md`](ui-catalog-v1.md), [ADR 0023](../architecture/09-architecture-decisions.md) |
| **UI catalog v2** | `ui-catalog/v2` | ✅ built · **built 2026-11-20** ([ADR 0075](../architecture/09-architecture-decisions.md), epic [#380](https://github.com/vymalo/another-agentic-system/issues/380)); it replaces v1, which is no longer detected | the orchestrator | agents that speak A2UI v1.0 | v1 under A2UI v1.0: the document `{catalogId, protocolVersion: "1.0", components}`, the same `catalogId`, catalog version 9 onwards, a new digest vector. | [`ui-catalog-v2.md`](ui-catalog-v2.md), ADR 0075, ADR 0023 |
| **Thread tools** | `thread-tools/v1` | ✅ built · accepted; every tool [its page](thread-tools-v1/the-tools.md#the-tools) defines is built on the orchestrator's side, `ask_agent` (2026-10-03, slice 10) and `request_upload` (6a, 2026-10-14; see **Uploads**) included; against the `chat` agent on the then pinned adam image (`sha-9f90f1e`, a scripted model) `dev/tools-e2e.sh` (the card, the relay), `dev/mentions-e2e.sh` (`ask_agent`; the asked agents are mocks) and `dev/user-tools-relay-e2e.sh` (a person's own server) passed (*verified 2026-11-28* in the log of CI run 46075358410, 2026-11-27); no run on the current pin `5883708` was checked | the orchestrator (an MCP endpoint per thread) | adam agents | One MCP endpoint per thread, opened by a token: the UI catalog, the answer announcement, the servers a person attached (relayed), the person's own among them (ADR 0046), `ask_agent`. | [`thread-tools-v1.md`](thread-tools-v1.md), ADR 0023, [0024](../architecture/09-architecture-decisions.md), [0026](../architecture/09-architecture-decisions.md) |
| **Steps** | `steps/v1` | ✅ built · accepted 2026-10-01; built (orchestrator, web, adam-rs) | the orchestrator reads it | adam agents | An agent's tool calls and its sub-agents' work reported as a tree of steps, with bounded input and output. | [`steps-v1.md`](steps-v1.md), [ADR 0025](../architecture/09-architecture-decisions.md), [0030](../architecture/09-architecture-decisions.md) |
| **Mentions** | `mentions/v1` | ✅ built · accepted 2026-10-02; built | the orchestrator | agents that coordinate others | The agents a person mentioned, as structured references, so the addressed agent can ask them with `ask_agent`. | [`mentions-v1.md`](mentions-v1.md), ADR 0026 |
| **Steer** | `steer/v1` | ✅ built · accepted 2026-10-02; built (orchestrator, adam-rs) | the orchestrator | agents that can read a message while they work | A message sent to a running task, read at the agent's next step. | [`steer-v1.md`](steer-v1.md), [ADR 0036](../architecture/09-architecture-decisions.md) |
| **Text stream** | `text-stream/v1` | ✅ built · accepted; built (orchestrator, web) | the orchestrator reads it | agents that stream their answer | An agent's reply as it is written (and its reasoning, marked), relayed live and logged once. | [`text-stream-v1.md`](text-stream-v1.md), [ADR 0027](../architecture/09-architecture-decisions.md), [0044](../architecture/09-architecture-decisions.md) |
| **Usage** | `usage/v1` | ✅ built · accepted 2026-10-08; built 2026-10-09 (orchestrator, web, adam-rs) | the orchestrator reads it | adam agents | The tokens of each model call and a task's totals (with the `sandbox` member, added 2026-10-27), attributed to the agent and its sub-agents. | [`usage-v1.md`](usage-v1.md), [ADR 0056](../architecture/09-architecture-decisions.md) |
| **A2UI** (not ours) | `https://a2ui.org/a2a-extension/a2ui/v1.0` | ✅ built · built; **v1.0 only**, the hard cutover of [ADR 0075](../architecture/09-architecture-decisions.md) (built 2026-11-20; its card entry, capabilities and actions are in [`ui-catalog-v2.md`](ui-catalog-v2/2-digest-version-and-the-lock/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)); `…/a2ui/v0.9.1` is not detected | A2UI's own specification; the orchestrator relays it, the web draws it | agents that answer with generative UI | Declarative surfaces an agent sends and a person's gestures come back as actions. | [`agui.md`](agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui), [ADR 0013](../architecture/09-architecture-decisions.md) |
| **Access tier** | `access-tier/v1` | 🧪 experimental · **proposed 2026-10-11; the orchestrator and the web are built (proven on mocks, `dev/tier-e2e.sh` against `mock-tiered`) and adam-coder lists it and keeps to it (adam-rs `bin/adam-coder/src/app.rs`, `crates/adam-a2a-runtime/src/tier.rs`, adam-rs #111); the two halves have not met in a scenario against the real coder** ([ADR 0061](../architecture/09-architecture-decisions.md)) | the orchestrator checks and sends it | agents that can work under a limit | What the agent may do on its own for one message, a word the person picks: `plan`, `edits`, `auto`, `bypass`. | [`access-tier-v1.md`](access-tier-v1.md) |
| **Uploads** | `uploads/v1` | ⚠️ partial · accepted as a design 2026-10-11; **the orchestrator's side is built (6a, 2026-10-14) against mocks**: the tool, the card, the ingest, the S3 store's presigned `PUT`; downloads by redirect (6b, off by default) are built too; the chart's files host and the web are not. **adam-rs lists `uploads/v1` on every card; what it serves depends on the revision** (adam-rs parity gap 10, *verified 2026-11-27*, source: the adam-rs repository at each revision). **At the stack's pin `5883708`** (`compose.yaml` `x-adam-image`, since 2026-11-28) it is **served in part**: the coder's `share_file` sends a file over the inline threshold by reference (`UPLOADS_INLINE_MAX_BYTES`, 10 MiB by default) when a message activated the extension (adam-rs `docs/reference/parity.md`, "gap 10, partly closed"; commit `e365ea83`, 2026-11-27, an ancestor of the pin); a folder agent has no such tool (adam-rs #282). At the previous pin `9f90f1e` it **served nothing**: the card listed the extension and the coder's `share_file` had no by-reference path. **No agent in the local stack can use `request_upload`**, whatever its pin serves: the stack keeps artifacts in a directory and sets no `artifacts.upload` (`dev/orchestrator.yaml`), and that store cannot presign, so no `dev/` scenario runs it | the orchestrator (a thread tool, `request_upload`) and the bucket | agents that make large files | A presigned `PUT` for one file too large for the message, straight to the bucket, then a reference. | [`uploads-v1.md`](uploads-v1.md), [ADR 0058](../architecture/09-architecture-decisions.md) |
| **Schedules** | `schedules/v1` | ⚠️ partial · the orchestrator's side is built against the in-process fake agent (2026-12-05); *unverified*: a deployed adam-rs agent with `A2A_SCHEDULES=true` (adam-rs PR 820, open), and the scenario `dev/agent-schedules-e2e.sh`, which only CI runs | the orchestrator (a worker) | agents that keep schedules | The agent keeps a person's schedule and its firings come back as tasks in the context `schedule/<id>@<due>`. | [`schedules-v1.md`](schedules-v1.md) |
| **File refs** | `file-refs/v1` | ⚠️ partial · the orchestrator's A2A adapter sends the parts, tested against the in-process fake agent (2026-12-06); no agent lists the extension; the run route sends parts behind `chat.parts`, on by default | the orchestrator | agents that take a person's files | A person's files named by id, never by link or bytes, with data parts, on a message and a steer. | [`file-refs-v1.md`](file-refs-v1.md) |
| **Questions** | `questions/v1` | ⚠️ partial · proposed 2026-12-06; **the orchestrator's A2A side is built (2026-12-07)**: it reads the set, records `questions_asked` and `questions_answered`, projects the interrupt and checks the answer; the embedded adapter, the web and the apps are not | this system; agents serve it | the orchestrator and the clients that draw questions | A step-by-step question set from an agent: up to 8 questions of six kinds, proposed answers with Other always beside them, attachments, skip, and helpers on an option. | [`questions-v1.md`](questions-v1.md), [ADR 0129](../architecture/09-architecture-decisions.md) |
| **Approvals** | `approvals/v1` | ⚠️ partial · experimental, proposed 2026-12-10; **the kinds are built (2026-12-10)**: the update, the events `tool_approval_asked` and `tool_approval_answered` in both stores, and the `vymalo.approval` frame; nothing writes them and nothing answers yet | this system; agents serve it | the orchestrator and the clients that draw the approval | A tool call the agent holds for the person's yes, said as data (the tool, the question and the arguments), and the answer allow or refuse by the call's id. | [`approvals-v1.md`](approvals-v1.md), [ADR 0135](../architecture/09-architecture-decisions.md) |
| **Network tier** | `network-tier/v1` | 🚧 planned · accepted 2026-11-26 (two amendments: the deployment's list, and no tier an agent cannot enforce); nothing built | the orchestrator checks and sends it | agents that run code or fetch | How much network what the agent runs may reach for one message: `offline`, `allow-list`, `open`. | [`network-tier-v1.md`](network-tier-v1.md), [ADR 0062](../architecture/09-architecture-decisions.md) |
| **Model relay** | `model-relay/v1` | 🚧 planned · accepted (kept) 2026-11-26 (the per-message model and effort pick is not this: it is built, `model-pick/v1`; the owner kept it, for agents that are not adam and do not sign their calls; shape proposed); nothing built, the proof (ANR-912's scenario) not built | the orchestrator (an OpenAI-compatible endpoint per thread) | agents that take their model from it | The agent's model calls go to the orchestrator, which forwards with its own key, records usage, enforces a budget and serves the person's pick. No model key in A2A. | [`model-relay-v1.md`](model-relay-v1.md), [ADR 0063](../architecture/09-architecture-decisions.md) |
| **Identity** | `identity/v1` | ⚠️ partial · accepted 2026-11-24 ([ADR 0064](../architecture/09-architecture-decisions.md)); **the orchestrator's side is built (2026-12-14)**: the assertion, the keys at `GET /identity/v1/jwks.json`, the `person` configuration and the send (2026-12-10), the procedures and the store that link a GitHub account, and the lease route of the person's token (2026-12-14), proven against in-process fakes; *unverified*: a real agent that verifies the assertion and redeems the lease (the coder's side, ADR 0072, is not built) | the orchestrator signs the assertion and serves its keys | agents that must know who the person is (the coder first) | A short-lived signed assertion of who the person is (a pseudonym, never the e-mail) and, when they linked it and the deployment allows, their GitHub account; the agent verifies it against the orchestrator's JWKS. A lease of the person's GitHub token (`POST /thread-tools/{threadId}/person/lease`, a plain route beside the thread-tools endpoint) lets the coder check the person's access before it touches a repository. Not the `person` member of `thread-tools/v1`, which is what the person said. | [`person-v1.md`](person-v1.md), [ADR 0064](../architecture/09-architecture-decisions.md) |

The table goes on in [`more-extensions.md`](more-extensions.md).

The platform's `release-channels/v1` is another extension the orchestrator reads, and it is defined by another-agentic-platform (`docs/extensions/release-channels-v1.md` in that repository), not here. The agent
registry contract (`agent-registry/v1`) is not an A2A extension: it is a linkset the orchestrator reads ([ADR 0022](../architecture/09-architecture-decisions.md)).

## How they all work

```mermaid
sequenceDiagram
  accTitle: Interaction: how they all work
  autonumber
  participant W as Web (or another client)
  participant O as Orchestrator
  participant A as Agent
  W->>O: a message, with whatever the extension needs (a tier, a pick, mentions)
  O->>A: read the card (live, every send)
  A-->>O: capabilities.extensions, the URIs it lists and their params
  O->>O: use only an exact URI with well-formed params, check the person's roles
  O->>A: the message, the URI in A2A-Extensions and message.extensions, the data in metadata
  A-->>O: the task, extension data in its metadata (an echo, a step, a usage report)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: how they all work
  [*] --> Unlisted: the card does not list the URI
  [*] --> Listed: the card lists the exact URI, params well formed
  Unlisted --> Plain: plain A2A, nothing sent, no control in the web
  Listed --> Activated: the message needs it and the roles allow it
  Listed --> Plain: the message does not need it
  Activated --> Used: the agent reads the metadata and keeps to the contract
  Activated --> Failed: the card stopped listing it at the send, so nothing is sent
  Plain --> [*]
  Used --> [*]
  Failed --> [*]
```

An extension that carries a choice of the person (the tiers, the model) is **never silently dropped**: when the card no longer honours it at the send, the job fails and nothing is sent. An extension that carries a **hint**
(`locale/v1`) is the opposite: an agent that does not list it, or lists it badly, is sent the plain message, because a hint that cannot be delivered is dropped and is never a reason to hold a person's words back.

## Writing one

A page in this directory, named `<name>-v1.md`, with: the URI, one `- **Status:**` line before the first section that starts with the index's icon and word (then ` · `, the date and whose words), where it was decided, who defines and who uses it; the purpose; who does what; a `sequenceDiagram` for the
interaction and a `stateDiagram-v2` for the lifecycle; the card; the activation; the message; what the orchestrator checks and what it only passes; the security notes; what the build changes; what a build is
tested for; and *verified* and *unverified* facts with their date and source. Add its row to the table above and to [`README.md`](README.md), decide it in an ADR (`write-adr`), and when an adam agent
supports it, that is said in adam-rs's skill `adam-a2a-extensions` (vendored here, updated through the skills CLI, never by hand).
