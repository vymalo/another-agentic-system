# A2A extension: thread tools (v1): Attached servers and the relay (slice 8)

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## Attached servers and the relay (slice 8)

*Written 2026-10-02 on the owner's decisions of plan 11 (the servers come from the YAML configuration, who may attach, the
icons, no doubled steps); contract accepted on the owner's delegation. **Built (2026-10-02):** what is attached and by
whom (the configuration, the events, the API, the message's `attached`) and the relay (the tools on the endpoint, the step
of a call, the error table: `RelayTools`, behind the binary's feature `tool-relay`). It amends the plan of
[ADR 0024](../../architecture/09-architecture-decisions.md) as that ADR's status note of 2026-10-02 says.*

### What is attached, and by whom

- **The deployment lists the servers a person may attach**, in the `toolServers` section of the orchestrator's YAML
  ([`config.md`](../config.md), [ADR 0034](../../architecture/09-architecture-decisions.md)): per server
  `id`, `name`, `description`, `url` (`http(s)`, no credentials in it), `icon` (a `data:` URI of at most 8 KiB),
  `bearer` (a **secret reference**), `headers` (header name to a **secret reference**; `Authorization`, `Accept`,
  `Content-Type`, `Host`, `Mcp-Session-Id`, `Mcp-Protocol-Version` and `Last-Event-ID` are refused), `tools` (an allow-list
  of upstream tool names, default all), `agents` (the agent ids it may be attached for, default every agent), `defaultFor`
  (the agent ids whose new threads start with it attached, default none) and `timeoutSecs` (1 to 600, default 120). The keys are in [`config.md`](../config/toolservers/every-key-continued.md#toolservers) and its schema; the
  loader refuses a bad list at startup (exit 78). A person cannot enter a URL here: this list is the deployment's. (With `userToolServers.enabled` a person who holds `tools.user.add` adds servers of their own on top, [ADR 0046](../../architecture/09-architecture-decisions.md), [`config.md`](../config/usertoolservers/every-key-continued.md#usertoolservers); they are attached and relayed [below](a-person-s-own-servers.md#a-persons-own-servers).)
- **Who may attach:** anyone with `thread.write` on the thread, for the servers whose `agents` list includes the thread's
  agent. There is no per-role filter yet. The set is at most 16 servers; the thread records `tools_attached` and
  `tools_detached` ([ADR 0004](../../architecture/09-architecture-decisions.md)) and carries the set from job to job.
  An unknown server, one not allowed for the agent, or more than 16 is a **422**. *Built (2026-10-02):* a person attaches
  when the thread is created (`forwardedProps["vymalo.tools"]`, [`agui.md`](../agui/suggestions/suggestions-3.md#attaching-mcp-servers)) and afterwards
  with [`PUT /api/threads/{threadId}/tools`](../../../orchestrator/schema/chat.cstack) (`putThreadTools`).
  *Built (2026-12-08):* a new thread whose agent a server's `defaultFor` names starts with that server attached too.
  It is in the same commit as the person's own choice and as their `tools_attached`. The person detaches it like any other. A fork
  keeps the set it copied and adds no default. `defaultFor: ["*"]` names every agent (those a registry adds later too), within the server's `agents`. The picker reads
  [`GET /api/tool-servers`](../../../orchestrator/schema/chat.cstack) (`listToolServers`): id, name, description, icon and the agents it is for, never
  a URL or a credential. A person's own server also has `status`, `reason` and `authKind` ([`userToolServers`](../config/usertoolservers/every-key-continued.md#usertoolservers)). A thread that is not the caller's is a 404, whatever their roles
  ([ADR 0039](../../architecture/09-architecture-decisions.md)); a role without `thread.write` gets a 403 `forbidden`. A server a deployment stops listing stays attached to the threads that have
  it, is not told to the agent and can be detached.
- **Icons are `data:` URIs from the configuration only.** The relay never fetches an icon from a URL and drops the icons an
  upstream server offers (open question 38); the screen draws a `data:` icon and a generic one otherwise.
- **Credentials** live in the orchestrator's configuration and environment, by reference, and appear in no A2A message, no
  event, no outbox row and no log line. The upstream sees `Authorization: Bearer …` only on the orchestrator's own request.

### The tools on the endpoint

The relay is a **provider** of the endpoint (`ThreadToolProvider`). For a request from a caller, it serves the attached
servers allowed for that caller's agent.

- **`tools/list`.** For each such server, the upstream `tools/list` (no cache: each request lists again), the allow-list
  intersected with what the upstream says. A tool is named **`<server>__<tool>`** and left out (with a warning) when that
  name does not fit `^[A-Za-z0-9_-]{1,64}$` (the longest name a model API takes; *unverified* here, the limit of the
  providers the orchestrator's agents use) or the tool's own name starts with `_`. The id has no `_`, so the first `__` is
  the split. `title` is the upstream's, else `"<server name>: <tool>"`; `description` is the upstream's, cut at 8 KiB;
  `inputSchema` is the upstream's (with `"type": "object"` when missing); `outputSchema` and `annotations` are passed on
  (the deployment trusts the servers it lists); `icons` is the configured icon as `[{"src": "data:…"}]`, or none. A server
  that cannot be listed is left out of the answer and logged; it never fails the whole list.
- **Each tool's `_meta`** says what the orchestrator does with a call:

  ```json
  {"_meta": {"thread-tools/v1": {"reportsStep": true, "timeoutSecs": 125}}}
  ```

  | Member | Meaning |
  |---|---|
  | `reportsStep` | `true`: **the orchestrator reports each call of this tool as a step**, with the server's icon ([`steps-v1.md`](../steps-v1/3-the-report.md#6-steps-the-orchestrator-reports-itself)). The agent SHOULD NOT report a step of its own for the call: it would be drawn twice. Absent or `false`: the orchestrator reports nothing for this tool, and the agent reports as it likes. Every relayed tool and `ask_agent` say `true`; `get_ui_catalog` and `turn_output` say nothing |
  | `timeoutSecs` | The longest the orchestrator lets a call of this tool run: the server's `timeoutSecs` plus 5 for a relayed tool, the ask's timeout plus 30 for `ask_agent`. The agent SHOULD use it as the time it waits for the call, in place of a fixed default, **capped by its own limit** (adam-rs: `THREAD_TOOLS_MAX_CALL_SECS`, default 3600; 60 seconds today for every call). Absent: the agent's default |
  | `loading` | `"eager"`: **the agent keeps this tool in every model request**, even when it starts lean and loads the other attached tools on demand. The orchestrator says it on every tool of a server the deployment attaches to the calling agent's new threads by default ([`toolServers[].defaultFor`](../config/toolservers.md)), and on no other tool: not on a person's own server, and not on the same server when another agent calls. Absent: the agent's own default; adam-rs puts the tool behind one searchable loader, `load__group__mine`, for an agent whose `tools_loading` is `lazy` (the default) or `searchable` (adam-rs ADR 0066, slice S2). The value changes when the agent's model sees the tool, never whether the agent may call it. An agent that does not read it offers the tool as before. *Built 2026-12-08* |

  **The key.** MCP reserves `_meta` for protocol metadata and gives its keys a format: an optional prefix of dot-separated
  labels followed by a slash, then a name (*verified 2026-10-02*, [below](verified-and-unverified-2026-10-02.md#verified-and-unverified-2026-10-02)). The full URI
  of this extension is not a key of that format, so the key here is **`thread-tools/v1`** (prefix `thread-tools`, name `v1`,
  not a reserved prefix). The A2A message's metadata, which A2A leaves to extensions, keeps the full URI.
- **`tools/call`.** The request's `_meta["thread-tools/v1"]` may carry, both optional and at most 256 bytes each:

  | Member | Meaning |
  |---|---|
  | `callId` | The agent's own id for this call, **stable across a retry of the same call** (adam-rs journals it, so a step retried after its lease expired sends the same one). The step the orchestrator reports takes its id from it, so a retry reports the same step again, not a second one. For `ask_agent` it is the [dedupe key](ask-agent.md#dedupe-by-call-key) |
  | `parentStepId` | The [`steps/v1`](../steps-v1.md) id (the agent's own, as it reported it) of the step this call runs under. The orchestrator's step nests under it. Absent: under the caller's top, the agent's invocation (or the ask's step, for an asked agent) |

  A relayed call is **at least once** on a retry: the orchestrator does not hold a result, so a retried call of a tool with
  side effects is made again upstream. Whether that is safe is the tool's, as for any MCP client that retries.

### The step of a call

For a tool that says `reportsStep`, the orchestrator records a step for each call through the same input an agent's step
takes (`Input::Step`, [steps-v1 section 6](../steps-v1/3-the-report.md#6-steps-the-orchestrator-reports-itself)), attributed to the calling
agent: `kind: tool`, `label` `"<server name> · <tool>"`, `icon: "mcp-server:<id>"` (an agent cannot claim that icon),
`state: running` when the call starts, and the same id again with `completed`, `failed` or `canceled` when it ends, with
`detail` the public error (at most 200 characters) when it failed. **The step carries its `input` and `output`**
([ADR 0030](../../architecture/09-architecture-decisions.md), which overrides the earlier
plan that a relayed call's arguments and results are not logged): the `input` is the call's arguments and the `output` the
result's text, under the same bounds and redaction, and **no credential is ever in either**. The agent receives the
**whole** result (up to 256 KiB); the step keeps its 8 KiB. A step that cannot be committed (a busy store) is logged and does
not fail the call. Exactly one step is reported per call.

This is what makes the existing rule of [`steps-v1.md`](../steps-v1/3-the-report.md#3-the-report) enforceable: an agent that sees
`reportsStep: true` knows the orchestrator reports the call, and one that sees nothing knows it does not. The orchestrator
does not merge or drop a step an agent reports (steps are data from the agent, steps-v1 section 3): an agent that reports
one anyway has two lines on screen.

### Errors of a call

| Situation | The agent gets | Step |
|---|---|---|
| The name is not on the endpoint: unknown, detached, left out by the allow-list or the agent filter | JSON-RPC `-32602` (unknown tool) | none |
| The caller's task is over (the thread is terminal, the job is not the token's, the ask finished) | a result with `isError: true`, "this task is over" | none |
| The server cannot be reached, or the connection times out | `isError`: "the MCP server '<name>' could not be reached; the call did not run" | `failed` |
| No answer within the server's timeout | `isError`: "no answer within N s; it may still be running on the server" | `failed` |
| The server answers 401 or 403 (a 403 with no challenge is told apart by the client as `Forbidden`; for the deployment's servers the words are the same) | `isError`: "the MCP server refused the orchestrator's credentials" (and the operator's log has a warning) | `failed` |
| The server answers with a JSON-RPC error | `isError` with its message, at most 1 KiB | `failed` |
| The server's result has `isError: true` | passed through as it is | `failed`, `detail` its first line |
| The result is over 256 KiB | the content cut, with a note appended | `completed` |
| The agent cancels the call or drops the connection | the upstream call is dropped | `canceled` |

A server that the deployment no longer lists, or whose credentials were rotated, fails like the rows above: the thread keeps
the attachment, and the failure names the server, never a credential.
