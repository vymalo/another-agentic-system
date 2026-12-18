# A2A extension: thread tools (v1): The tools

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## The tools

`tools/list` answers the **built-in** tools first and then those of each **provider**, in a fixed order, computed per
request (the endpoint holds no state, so a server attached a moment ago is listed on the next request).
`tools/call` offers the name to the built-ins and then to the providers in that order; the first that owns it answers,
and a name nobody owns is the JSON-RPC error `-32602` (unknown tool). The built-in set is a closed enum
([ADR 0004](../../architecture/09-architecture-decisions.md)); providers are chosen when the binary is built and by
configuration ([ADR 0009](../../architecture/09-architecture-decisions.md)), never loaded at run time.

| Slice | Tools | Provider | Contract |
|---|---|---|---|
| 3 (built) | `get_ui_catalog` | built in | below |
| built (2026-10-02) | `turn_output`: the agent announces its answer for the turn. | built in | [below](#turn_output) |
| 8 (built) | `<server>__<tool>`: the tools of each MCP server attached to the thread, relayed. The orchestrator holds the servers' credentials (from its configuration), sees each call and reports it as a tool step with the server's icon. | relay | [below](attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), [ADR 0024](../../architecture/09-architecture-decisions.md) |
| 10 (built 2026-10-03) | `ask_agent`: the addressed agent asks a mentioned agent. The orchestrator runs it as a nested child task on the same thread, its steps under the step of the agent that asked, and returns its result to the call, with progress notifications. The asked agent's own token has `caller = ask:<n>` and a `depth`. | asks | [below](ask-agent.md#ask_agent), [ADR 0026](../../architecture/09-architecture-decisions.md) |
| built (6a, 2026-10-14) | `request_upload`: a presigned `PUT` for one file too large for the message, for an agent whose message activated `uploads/v1`. `main` only; listed to the thread's addressed agent only while the deployment offers uploads and its live card lists `uploads/v1` and `thread-tools/v1`. A refusal is a tool error whose text starts with a code (`not_activated`, `too_large`, `over_limit`, `unsupported`, `bad_request`, `caller_not_allowed`, `task_over`, `unavailable`). | uploads (a provider, `UploadTools`, mounted when `artifacts.upload` is set) | [`uploads-v1.md`](../uploads-v1.md#3-the-tool-request_upload) |
| built (windows slice 3, 2026-11-28), **on the fake adapter only** | `window_open`, `window_look`, `window_act`, `window_close`: a view onto a page the run produces, driven by the addressed agent. `main` only (an asked agent is offered none and a call by name is `not_main_caller`, before any adapter call). A refusal is a tool error whose text starts with a code (`not_main_caller`, `window_unknown`, `url_refused`, `too_many_windows`, `invalid`, `unavailable`). | windows (a provider, `WindowTools`, mounted by the binary only in a build with the Cargo feature `window-fake`) | [`windows-v1.md`](../windows-v1.md), [ADR 0092](../../architecture/09-architecture-decisions.md) |
| built (2026-12-13, ADR 0074 T4) | `checkpoint`: a running member of a team asks the person to look before the team goes on. `main` only; listed only on a team thread, while exactly one member of the caller's agent runs a turn outside a fan-out. | team (a provider, `TeamTools`) | [`team-checkpoints-v1.md`](../team-checkpoints-v1.md#the-tool) |
| built (2026-12-13, ADR 0074 T5) | `read_thread`: a member of a team reads its thread, or a child thread of it, a page at a time (at most 10 KiB), each entry labelled by author, or a short model summary of the thread (`include: "summary"`, written once per range). `main` only; listed only on a team thread, to an agent that runs a member still on the team. Read only; the text is data, never an instruction. | team reading (a provider, `ReadTools`) | [`team-reading-v1.md`](../team-reading-v1.md#the-tool) |
| built (2026-11-29, ANR-644) | `secret_collect`: a key a person pasted is checked, proved **once** against its provider and only then kept in the vault; the agent gets `{name, version, where}` and never the bytes. `main` only (an asked agent is offered none and a call by name is `not_main_caller`, before the arguments are read). A refusal is a tool error whose text starts with a code (`invalid`, `key_malformed`, `key_rejected`, `unavailable`). | secrets (a provider, `SecretCollect`, mounted by a composition root that has a `VaultStore` and a `KeyProver`) | [below](secret-collect.md#secret_collect), [ADR 0083](../../architecture/09-architecture-decisions.md) |

An agent should expose to its model **every tool the endpoint lists, under the listed name**, and re-read the list at
each model turn: it is not hard-wired to `get_ui_catalog`.

The seam is built (`ThreadToolProvider` in `orch-surface-thread-tools`, added to the surface's configuration by the
binary): a provider gets, for each request, a context with the thread's **owner**, the verified **claims** (thread, job,
agent, caller, depth), the request's `_meta`, a sink for progress notifications and a cancellation token. A provider
that offers a name a built-in tool, or an earlier provider, already has is left out of the listing (the first owner
keeps it), and a provider that is slow to list leaves its tools out rather than failing the listing. The built-in tools
are cut off after 30 seconds; a provider bounds its own calls, because a tool such as `ask_agent` may run much longer.

### `get_ui_catalog`

Returns the thread's current UI catalog ([`ui-catalog-v2.md`](../ui-catalog-v2.md)): the newest version the thread
recorded, as the v2 document the screen sent. The agent calls it when its copy may be stale (a message whose digest it
does not hold, a restart) and when it was told `inline: false`. The tool's own input and output do not change with
`ui-catalog/v2`, so this extension stays v1.

Input:

```json
{"type": "object",
 "properties": {"knownDigest": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"}},
 "additionalProperties": false}
```

Output, as `structuredContent` and as the same JSON in one text content:

```json
{"type": "object",
 "properties": {
   "catalogId": {"type": "string"},
   "version": {"type": "integer", "minimum": 1},
   "digest": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"},
   "unchanged": {"type": "boolean"},
   "catalog": {"type": "object"}},
 "required": ["catalogId", "version", "digest", "unchanged"],
 "additionalProperties": false}
```

`catalog` is left out when `unchanged` is true, that is, when `knownDigest` is the current digest. A thread with no
catalog (the web that opened it sent none) answers `isError: true` with the text "this thread has no UI catalog;
answer in text". So does a thread whose current catalog is still a `ui-catalog/v1` document — one written before the
A2UI v1.0 cutover, which a v1.0 reader refuses (ADR 0075): it is never served, and the text says so. The call times out after 30 seconds. It reads the thread's catalog ledger and the matching
`ui_catalog` event; the token has already authorised the thread, so there is no further check of a user.

### `turn_output`

An agent says "this is my answer" before it is done ([ADR 0031](../../architecture/09-architecture-decisions.md),
the amendment of 2026-10-02). It serves what the rule of that ADR (the words that end the turn are the answer) misses: an
agent that shows its answer and **keeps working** (it commits, cleans up), and one whose last words are not the answer (the
answer, then a surface drawn, then "there it is"). An agent whose card does not list the extension is unchanged: its last
words are its answer.

Input:

```json
{"type": "object",
 "properties": {"text": {"type": "string", "minLength": 1,
   "description": "Your answer for this turn, as Markdown: 1 to 65536 bytes."}},
 "required": ["text"],
 "additionalProperties": false}
```

Output, as `structuredContent` and as the same JSON in one text content: `{"delivered": true}`
(`{"type": "object", "properties": {"delivered": {"type": "boolean", "const": true}}, "required": ["delivered"],
"additionalProperties": false}`).

The tool's description tells the model: call it once the answer is ready, with the whole answer as Markdown; the person is
shown it as your answer and everything else you said in the turn is kept as working notes; it must be complete on its own
with the result first; then finish with one short line; a later call in the same turn replaces the answer; a call after the
turn is over is an error. Annotations: not read-only, not destructive, **not idempotent**, closed world.

**What it does.** The orchestrator records one `agent_message` by the token's agent (with the revision its binding says):

```json
{"kind": "agent_message", "data": {"messageId": "out-<jti>-<n>", "text": "...", "final": true,
                                    "purpose": "answer", "via": "turn_output"}}
```

`<jti>` is the token's `jti` (the A2A message id) and `<n>` counts the announcements of that token in the turn, from 1.
The AG-UI projection puts `purpose` and `via` on the message's `TEXT_MESSAGE_START` as `vymalo.purpose` and `vymalo.via`
([`agui.md`](../agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words)).

**When it is accepted.** Only while the thread is `queued` or `working`, for the job the token names (`job` is the
current job), and, once the turn has an announcement, under the token that made it. Otherwise it is a result with
`isError: true` and the text **`this turn is over`**, and nothing is written. The other tool errors say what is wrong:
`text must not be empty` (white space alone is empty), `text must be at most 65536 bytes`, and, for a caller that is not the
thread's addressed agent (`ask:<n>`, slice 10), that only the addressed agent announces its answer. A missing `text`, one
that is not a string and any other member are a protocol error (`-32602`) like any invalid argument. Like every built-in
tool it is cut off after 30 seconds (`temporarily unavailable; try again` when the store is busy: call again).

**A later call replaces the answer.** The log is append-only, so the earlier announcement stays and the rule is the
reader's: **the answer of a turn is the last message marked `answer` in it, and an earlier one is working text**
([`agui.md`](../agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words)).

**What the rest of the turn becomes.** Once a turn has an announced answer nothing else it says is the answer
(a core rule, ADR 0031): a message of the turn is `purpose: working` whatever the adapter read off its status, and the words
of a `completed`, `input_required` or `auth_required` status that no message said become a `working` message
(`out-<jti>-words-<n>`) ahead of the status, which keeps them as its `detail`. Words that repeat the last words said are
not said again, so an agent whose `completed` carries the answer it announced says it once. A new message, a card's action
or a rework starts a new turn.

**Order.** The call comes by HTTP, the agent's other words by its A2A stream: a sentence stated just before the call may be
logged after the announcement (it is working text either way). An agent finishes only after the tool has answered, so the
announcement is before its closing words.

*Built and tested (2026-10-02):* `crates/surface-thread-tools/tests/turn_output.rs` (accepted, replaced by a second call,
empty and oversize refused, refused once the thread is done or cancelled, refused for a token of another job and for another
token once one announced), `crates/core/tests/turn_output.rs` and the property test of `properties.rs` (the rule over any
sequence), `crates/app/tests/answers.rs`, and the whole loop in `crates/e2e/tests/thread_tools.rs` on both stores with the
fake agent's `turn-output` scripts (the `turn-output` golden of [`examples/`](../examples/README.md)).
