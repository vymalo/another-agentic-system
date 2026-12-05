# A2A extension: steps (v1): 3. The report

This page is part of [A2A extension: steps (v1)](../steps-v1.md).

## 3. The report

A step is a `TaskStatusUpdateEvent` whose `status.state` is `working` and whose `status.message` has **one text part**
(a plain label: what a client that ignores the extension shows) and, in the **message's `metadata`**, under the URI:

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/steps/v1": {
  "id": "acp:call_2:toolu_01",
  "parentId": "tool:call_2",
  "kind": "command",
  "label": "npm test",
  "state": "running",
  "icon": "execute",
  "detail": "12 passed, 1 failed",
  "input": {"command": "npm test", "cwd": "web"},
  "output": {"text": "FAIL src/sum.test.ts ...", "error": true}
}}
```

| Member | Required | Meaning |
|---|---|---|
| `id` | yes | 1 to 128 bytes, printable, unique **within the task**. The orchestrator makes it unique within the thread by prefixing the task id. |
| `parentId` | no | The id of a step reported earlier in the same task. Absent: a step at the top, under the agent. |
| `kind` | no | `subagent` (an agent working for this one; its steps nest under it), `tool`, `command`, `message` (something said that deserves a line). Absent or unknown: `tool`. |
| `label` | yes | Plain text, one line. At most 200 characters (more is cut, ending in `…`). |
| `state` | yes | `running`, `waiting` (for a permission, a person, another step), `completed`, `failed`, `canceled`. The last three **end** the step. |
| `icon` | no | One of `agent`, `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `web`, `git`, `test`, `file`, `tool`, `opencode` (the step that hands work to OpenCode over ACP: a client draws OpenCode's logo, or a terminal-agent glyph where it may not, and the label says what it does). Anything else is ignored: the step stays, without an icon. |
| `detail` | no | Plain text: a result, a failure. At most 1000 characters (more is cut, ending in `…`). Line breaks are kept. |
| `input` | no | **A JSON object: what the tool was called with** (its arguments), on the step's start or on the first report that has it. See [Input and output](#input-and-output). |
| `output` | no | **An object `{text, truncated?, bytes?, error?}`: what the tool returned**, on the step's end. See [Input and output](#input-and-output). |

Semantics:

- The first report of an id **starts** the step, later ones **update** it, `completed`, `failed` or `canceled` **end**
  it. A report after the end starts it again (a retry).
- Agents SHOULD send at most one update per step per second; the start and the end always. The orchestrator keeps
  only a few updates anyway ([coalescing](#4-what-the-orchestrator-logs)).
- A step that is reported ended without having started is one event, an end.
- **`input` and `output` are read leniently.** A member of the wrong type (an `input` that is not an object, an `output`
  with no string `text`) is dropped **and the step is kept**: unlike the members above, which identify the step, they
  never cost it. An agent that sends neither is a step as before.
- **Metadata that does not validate is ignored** and the status is read as plain A2A: no `id`, no `label`, no `state`,
  a `state` that is not one of the five, a member of the wrong type. A report is data from an agent and is checked as
  such, again in the core ([`StepReport::sanitize`](../../../orchestrator/crates/core/src/step.rs)): ids with control
  characters, an id over 200 bytes once prefixed, or a label that is empty once its whitespace is gone drop the report.
- A step's text is **untrusted**: a screen draws it as text.
- **A call of an MCP server's tool is labelled `server__tool`** (`github__list_commits`), the name the model knows it by. That
  is a convention of the adam agents, not a member: a client MAY read it, as the web does, drawing the tool as words ("List
  commits") and a server it knows by name with that server's mark or a glyph of its own, and keeping the label itself for whoever
  debugs. The vocabulary of `icon` is unchanged by it (an agent that wants a particular glyph still sends one of the names).
- An agent SHOULD NOT report a step for a call it makes on a [thread tool](../thread-tools-v1.md) that says
  `reportsStep: true` in its `_meta` (every relayed tool of an attached MCP server, and `ask_agent`): the orchestrator
  reports those itself, with the tool server's icon, and a second step of the agent's would be drawn beside it
  ([`reportsStep`](../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8)). A thread tool that does not say it
  (`get_ui_catalog`, `turn_output`) is not reported by the orchestrator, and the agent reports it as it likes. The
  orchestrator does not merge or drop an agent's step: a step is data from the agent, as above.

### Input and output

*Added 2026-10-02 ([ADR 0030](../../architecture/09-architecture-decisions.md)); additive.*
"What did it search for, and what did it find" is the question a person has when a tool step does not do what they
expected, and `detail` (one short human line) cannot answer it.

| Member | Shape | Sent |
|---|---|---|
| `input` | a JSON object (the call's arguments) | with the start, or with the first report that has one; a later report that repeats it is not logged again |
| `output` | `{"text": string, "truncated"?: true, "bytes"?: number, "error"?: true}` | with the end. `text` is what the tool returned, or, when the step failed, the error it returned (`"error": true`). `truncated` says `text` is not all of it (the agent cut it), `bytes` is the size of all of it |

`detail` stays the short line. An agent that cuts a long result itself SHOULD keep its head and its tail (errors are at
the end) and say `truncated` and `bytes`.

**The orchestrator bounds and redacts both, whatever the agent did** (the core's door,
[`StepReport::sanitize`](../../../orchestrator/crates/core/src/step.rs); the agent SHOULD redact what it knows exactly
first, as adam-coder redacts its own secrets):

| What | Bound |
|---|---|
| `input` | At most **4096 bytes** serialized. Strings longer than 512 characters are cut, ending in `…`; an `input` still over 4096 bytes is replaced by `{"_cut": true, "bytes": n}` (`n`: its size before the strings were cut). Nested deeper than 12 levels: the rest is `"…"`. An empty object is no input |
| `output.text` | At most **8192 bytes**: a longer text keeps its head (three quarters) and its tail with a line between that says `… n bytes not kept …`, and `truncated` and `bytes` are set. An empty text is no output unless `error` |
| a job | At most **2 MiB** of `input` and `output.text` together over all the steps of one job. Past it a member is dropped and the step is logged with `ioDropped: true`; the step itself is always kept |
| characters | Control characters other than line break and tab are removed, in keys too |
| credentials | The value under a key that ends in `authorization`, `api_key`, `apikey`, `token`, `secret`, `password`, `passwd`, `private_key`, `cookie`, `credential(s)` or `upload_id` (an upload slot's id, [`uploads/v1`](../uploads-v1.md)) becomes `"[redacted]"`; text that looks like a bearer or basic credential, a JWT, a GitHub token, an `sk-` key, an AWS key id, a Slack token, a private key block, a password in a URL, a `password=` / `token=` pair, the `X-Amz-Signature=`, `X-Amz-Credential=` or `X-Amz-Security-Token=` of a presigned URL, or a JSON member `"uploadId": "..."` is replaced by a marker. Redaction runs **before** the cut |

**Redaction is a filter, not a guarantee.** A secret in a shape no rule knows passes. The record can be turned off for a
deployment (`ORCH_STEPS_RECORD_IO=false`: a step is then its label and detail only), and the log is as sensitive as the
chat. A step's text is untrusted: a screen draws it as text.

## 4. What the orchestrator logs

Each valid report becomes an `agent_step` event ([`chat.cstack`](../../../orchestrator/schema/chat.cstack)), attributed to the agent:

```json
{"seq": 5, "kind": "agent_step", "actor": {"type": "agent", "name": "coder", "revision": "rev-2"},
 "data": {"id": "task-1/acp:call_2:toolu_01", "path": ["task-1/tool:call_2"], "kind": "command",
          "label": "npm test", "state": "failed", "phase": "end", "icon": "execute", "detail": "1 failed",
          "output": {"text": "FAIL src/sum.test.ts\n1 failed, 12 passed", "error": true}}}
```

`path` is the chain of step ids the step runs under, outermost first (the parent's own path and the parent; at most the
8 nearest). `phase` says which moment of the step the event is: `start`, `update` or `end`. `input` is logged once per
step (with its start), `output` with its end, and `ioDropped: true` marks an event whose `input` or `output` the job's
budget had no room for ([Input and output](#input-and-output)). With `ORCH_STEPS_RECORD_IO=false` the log has neither.

**The log is bounded.** The job's ledger (`threads.job`, so every replica decides the same) remembers which steps are
open and how many updates each logged:

| The step is | The report is | The log gets |
|---|---|---|
| not open | running or waiting | a `start` (the step becomes open) |
| not open | an end | one `end` event (a step of one moment) |
| open | running or waiting | an `update`, while fewer than **4** were logged for it; else nothing |
| open | an end | an `end`, with the path the step started with; the step is no longer open |

So a step costs at most 2 + 4 events however often the agent reports. A job logs at most 2000 steps and tracks at most
256 as open (a report that would exceed either is dropped). Input and output add at most 2 MiB to a job
([Input and output](#input-and-output)). When the agent's task ends, whatever it left open is
forgotten with no event; the projection closes what it shows.

State: a report is taken while the thread is `queued` or `working` (the first one the log keeps moves a `queued` thread to
`working` and is preceded by an `agent_status` `working`, as if the agent had said so: a step is a sign of work, so an agent that
reports only steps is steered and shown as working). In `blocked` and `verifying` the work is not going on, and a late report is
dropped (a step does not answer the question a blocked thread waits on); for a finished thread it is a late update and is refused.

## 5. In AG-UI

A sub-agent step is a **subagent** of the run, nested under the one it runs in, and every step is a `vymalo.step`
activity attributed to the subagent it belongs to: see "Nested steps" in [`agui.md`](../agui.md). A client that knows
nothing of steps still gets the subagent frames the protocol defines.

## 6. Steps the orchestrator reports itself

The orchestrator emits the same event for work that does not come from the agent's own stream: a tool call it relays
for the agent ([ADR 0024](../../architecture/09-architecture-decisions.md)) is a `tool` step whose icon may
name the MCP server (`mcp-server:<id>`; an agent cannot claim that icon), and an agent it asked
([ADR 0026](../../architecture/09-architecture-decisions.md)) is a `subagent` step the asked agent's own
steps nest under. They go through the same rules (`Input::Step`, `App::record_step`), **including input and output**: the relay fills
them from the call it relays, under the same bounds and redaction ([ADR 0030](../../architecture/09-architecture-decisions.md)
overrides the earlier plan that relayed calls' arguments and results are not logged).

## Verified and unverified (2026-10-01)

*Verified 2026-10-01* against the A2A specification (<https://a2a-protocol.org/latest/specification/> and
<https://a2a-protocol.org/latest/topics/extensions/>):

- Extensions are declared in the card's `AgentCapabilities` as objects with `uri`, `description`, `required` and
  optional `params`.
- A client activates an extension with the `A2A-Extensions` request header, "a comma-separated list of extension
  URIs"; the agent should echo the ones it activated. `Message.extensions` lists "the URIs of extensions that are
  present or contributed to this Message".
- Extension data goes in the `metadata` map of the core structures; a `TaskStatus` has an optional `message` with
  `parts`.

*Verified 2026-10-01, by this repository's tests:* the adapter reads a step from the status message of a stream and of a
polled task under the same keys (`crates/a2a-mapping`, unit tests); it activates the extension on a send (the header and
`message.extensions`) and on a resubscribe, only for an agent whose live card lists the exact URI, and reads the card for
every call (`crates/agent-a2a/tests/steps.rs`); and the real stack (the dispatcher, both stores, the in-process fake agent
and the WireMock agent of `dev/`) logs the steps nested with their paths, keeps a chatty step to a start, four updates and
an end, and ends a step through another replica with the path it started with (`crates/e2e/tests/steps.rs`,
`wiremock_agent.rs`).

*Unverified:* how an A2A server holds the numbers of the metadata (none are used here), and whether every agent that
activates by header also needs `message.extensions` (both are sent, as for the other extensions).
