# A2A extension: thread tools (v1): ask_agent

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## `ask_agent`

*Slice 10. Written 2026-10-02, **built 2026-10-03** (PR-21; the as-built decisions are marked *as built* below). Decided in the status note of
[ADR 0026](../../architecture/09-architecture-decisions.md) (option A: the addressed agent coordinates); the
references it works from are [`mentions-v1.md`](../mentions-v1.md).*

The addressed agent asks an agent the person **mentioned** to do part of the work and waits for its answer. The orchestrator
runs the asked agent as a **child task of the same thread**, in a context of its own, with its steps nested under the step of
the agent that asked, and returns its result to the tool call with progress notifications.

**The access tier of an ask** ([`access-tier-v1.md`](../access-tier-v1/5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents), ADR 0061): the
tier of the asking agent's thread is not passed down, and `ask_agent` takes no tier argument. What passes is the **cap of the
person's roles on the asked agent**, pinned on its mention when the message was accepted: the orchestrator sends the ask under the
highest tier the asked agent's live card offers within the lower of its `default` and that cap, and the ask fails (no task starts,
`ask_finished` says why) when the card has no tier that low or lists the extension badly. A person with no cap on the asked agent
asks it under none, and an agent whose card lists no tier is asked as it always was.

The provider owns the name `ask_agent` for every caller. `tools/list` includes it only when the thread runs, the token's
job is its current one, the job has mentioned agents and the caller may still ask (its depth is below the limit); a call that
arrives when it is not offered (a list that went stale during a turn) is a **result with `isError`** that says why, not
`-32602`, so the model reads the reason. *As built:* the description names the agents that may be asked ("Agents you can
ask: a, b."), and an asked agent is offered `ask_agent` and the relayed tools **and none of the built-in tools**:
`get_ui_catalog` and `turn_output` are the addressed agent's, so they are not on an asked agent's endpoint (`-32602`).

### Input

```json
{"name": "ask_agent",
 "title": "Ask a mentioned agent",
 "description": "Ask one of the agents the person mentioned to do part of the work and wait for its answer. The agent does not see this conversation: put everything it needs in message. Asking the same agent again continues its conversation, and answers its question if it asked one in words. If the result has form: true, the agent showed the person a form: only the person can answer it, so tell them, and do not ask that agent again (the call is refused).",
 "inputSchema": {"type": "object", "additionalProperties": false, "required": ["agent", "message"], "properties": {
   "agent": {"type": "string", "description": "the agentId of a mention"},
   "message": {"type": "string", "minLength": 1, "maxLength": 16000},
   "timeout_secs": {"type": "integer", "minimum": 10, "maximum": 7200,
                    "description": "Lowers the ask's timeout; it never raises the deployment's"}}},
 "_meta": {"thread-tools/v1": {"reportsStep": true, "timeoutSecs": 1830}}}
```

Annotations: not read-only, not destructive, **not idempotent** (the same call key is, below), open world. A missing or
mistyped argument or an unknown member is `-32602` like any invalid argument.

### Result

As `structuredContent` and as the same JSON in one text content:

```json
{"ask": 2, "agent": "mock-browser", "state": "completed",
 "text": "Pictures: …", "artifacts": [{"name": "pitch.png", "uri": "…", "mimeType": "image/png"}]}
```

| Member | Meaning |
|---|---|
| `ask` | The number of the ask in the job, from 1 |
| `agent` | The `agentId` asked |
| `state` | `completed`, `input_required`, `auth_required`, `failed`, `rejected`, `canceled` or `timed_out` |
| `text` | The asked agent's last words, at most 64 KiB, **untrusted text** in the asker's model |
| `artifacts` | At most 20 `{name, uri?, mimeType?}`; a file is a reference to the thread's artifact store ([ADR 0032](../../architecture/09-architecture-decisions.md)), never its bytes |
| `question` | With `input_required` or `auth_required`: what the asked agent asks. Asking the same agent again **continues that task** with the answer, unless `form` is true |
| `form` | `true` when the asked agent **showed an interface and then waited** (`input_required` or `auth_required`), or when a claim that re-attached to its task saw it wait (it cannot know what the task drew): it waits for the **person's** answer to a form, and the person cannot see an asked agent's screens. The ask is over, the task is cancelled, and **asking that agent again in this job is refused** ([Refusals](#refusals)): a model never answers a form. Absent otherwise |
| `error` | With a failure: the public reason |

`isError` is true unless the state is `completed`, `input_required` or `auth_required`.

### Refusals

A refusal is a result with `isError: true`, **nothing written**. *As built:* it is the text alone, no `structuredContent`, and
the table is what the endpoint says word for word. A refusal that no row names (the registry's, a store that cannot answer)
is "temporarily unavailable; try again". The `agent.invoke` row says "the person may not use that agent": the roles are
not told.

| Situation | Text |
|---|---|
| The agent is not mentioned in this job | "you can ask only the agents the person mentioned: a, b" |
| The agent is the asker or one of its own ask chain | "an agent cannot ask itself or an agent already in its chain" |
| The depth limit is reached | "asks are nested at most N deep" |
| The job's limit of asks is reached | "this job has used its N asks" |
| The thread's limit of running asks is reached | "N asks are already running; wait for one to finish" |
| The agent is no longer listed | "agent '<id>' is no longer listed" |
| The person may not invoke the agent (`agent.invoke`, checked again here) | "the person may not use that agent" |
| The registry cannot answer | "the agent list is unavailable; try again" |
| The caller's task is over | "this task is over" |
| The call key was used for another ask | "this callId was used for another ask" |
| An earlier ask of the agent in this job ended with `form` | "<agent> is waiting for the person to answer a form it showed, and only the person can answer it: you cannot ask it again in this job. Tell the person that <agent> needs them, and that they can answer by talking to <agent> directly." |

### Limits

| Limit | Default | Range | Configuration |
|---|---|---|---|
| Depth: the asked agent's depth is its asker's plus 1; the addressed agent is 0 | **2** | 1 to 4 | `asks.maxDepth` |
| Asks per job | **16** | 1 to 64 | `asks.maxPerJob` |
| Asks running at once per thread | **4** | 1 to 16 | `asks.maxRunning` |
| Timeout of an ask | **1800 s** | 10 to 7200 | `asks.timeoutSecs` |
| `message` | 16,000 characters | fixed | |

An ask whose depth would pass `asks.maxDepth` is refused: with the default, the addressed agent asks A (depth 1), A may ask B
(depth 2), and B cannot ask. The keys belong to the `asks` section of the orchestrator's YAML ([`config.md`](../config/agents/steps-asks-models-tasks-ui.md#steps-asks-models-tasks-ui),
beside the variables `ORCH_ASK_MAX_DEPTH`, `ORCH_ASK_MAX_PER_JOB`, `ORCH_ASK_MAX_RUNNING` and `ORCH_ASK_TIMEOUT_SECS`; each is
range-checked at startup, exit 78). The core never reads a configuration: the limits are passed in the input
that records the ask ([ADR 0004](../../architecture/09-architecture-decisions.md)).

*As built, the `agent.invoke` row.* A role is a claim of a request's credential and is never stored, and an ask is made by an
agent while the person is not in the room, so the orchestrator cannot ask the person's own roles at that moment. The
mention was checked against them when it was written. What is checked again is the deployment's: **some role of the policy
lets its holders invoke the agent** (`Policy::any_role_may_invoke`), so an agent the configuration no longer names for
any role is refused for everybody ("the person may not use that agent", 403 at `App::ask`), and the registry still lists it
(422 "agent '<id>' is no longer listed"; a registry that cannot answer is a retry). The agent's **audience** ([ADR 0045](../../architecture/09-architecture-decisions.md)) is asked the same way, as *could anyone?*: an agent a registry lists with no audience is for administrators only, and is refused here with the same 422 when no role of the policy holds `admin`; the person's own roles were asked against the audience when they mentioned it. Both checks are made only for an agent
the person mentioned and for a call that is not a repeat: a repeat is answered from the ledger whatever has become of the
agent since.

### Dedupe by call key

The **call key** is `ask:<thread>:<caller>:<callId>`, from the request's `_meta["thread-tools/v1"].callId`. A second call with
the same key **re-attaches to the ask** instead of starting another: a running ask is waited for again, a finished one is
answered at once with its recorded result. This is why adam-rs sends a stable `callId`: a step retried after its lease
expired calls again, and a **dropped connection does not cancel the ask**, so the agent re-attaches by calling again. A call
with no `callId` has no key and is a new ask every time; an agent SHOULD send one. A second call with the same key and a
different `agent` or `message` is refused (the last row above). *As built:* the ledger keeps a digest of the agent and the
message beside the key (16 hexadecimal characters of a SHA-256: no words), so the check needs no text; a ledger that predates
the digest vouches for the agent only. A key is at most 256 bytes: `ask:<thread>:<caller>:` takes about 55, so a `callId` over
about 200 bytes is refused ("the callId is too long").
