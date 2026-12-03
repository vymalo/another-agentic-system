# AG-UI binding: Suggestions

This page is part of [AG-UI binding](../agui.md).

## Suggestions

*Built 2026-11-28 ([ADR 0035](../../architecture/09-architecture-decisions.md), its amendment of that day, ANR-1407).* After a job's
final answer (`done` or `blocked`), the orchestrator's own model is asked **at most once per job** for the next things the
person could say, from **the conversation's last exchange only** (the person's last message and the agent's final answer),
never the whole log. The answer is at most **three suggestions of at most 80 characters each**, in the thread's language by
the titles' rule, logged as one `thread_suggested{job, suggestions}` event. A slow or failed model gives **no suggestions and
no error**: the row is declined and the thread stays as it is. The suggestions **fill the message box and never send**
([ADR 0013](../../architecture/09-architecture-decisions.md), rule 7): no action, no message and no run of the agent is caused by
reading them.

They are **scoped to the job**, not to the thread: there is no `thread.suggestions` member of the snapshot and no field of
the thread resource. A client reads them from the event:

- **A live viewer** reads `ACTIVITY_SNAPSHOT{messageId:"suggestions-<job>", activityType:"vymalo.suggestions",
  content:{job, suggestions: [string], at}}`, where the event is in the log. The model's answer comes after the job's end, so
  the run is normally closed by then: the event opens a producer-initiated run of its own that holds the card and closes at
  once (as a late CI card does), which a client with nothing else to show for it drops.
- **A viewer that connects later** reads the same card where the event is in the replay, so a reopened finished thread
  still offers the suggestions of each job that asked.
- **The export** holds the `thread_suggested` event in its `events`, as it holds every event; there is no separate field.
- **A fork** starts with **no suggestions ledger**: suggestions belong to the job that asked, and the fork's jobs are its
  own, so its first job to end asks. The parent's `thread_suggested` events are copied with the prefix as history, as its
  title and description are (ADR 0029 copies the log whole): the projection says them for the parent's jobs, and what the
  fork's agent is told of the conversation has none.

`GET /api/config` does not mention the task; `tasks.suggestions` in the configuration is what turns it on
([`config.md`](../config.md)), and no `tasks.suggestions` means no row, no model call and no event.

Goldens: `suggestions.events.json` (a job's `done`, then the model's `thread_suggested`) and
`agui/suggestions.agui.json` (what a live viewer reads for it).

## Attaching MCP servers

*Built 2026-10-02 ([ADR 0024](../../architecture/09-architecture-decisions.md), slice 8; the relay of the attached
servers' tools is built too, [`thread-tools-v1.md`](../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), and its calls are
[tool steps](#a-relayed-call-is-a-step) below).* A person attaches servers from the
deployment's list (`toolServers` of [`config.md`](../config/toolservers.md#toolservers), read with `GET /api/tool-servers`) to a conversation and
detaches them again. Two doors, one event each way:

- **When the thread is created**: `forwardedProps["vymalo.tools"]: ["websearch"]` on the run that creates it. The creation commit
  holds the `user_message`, then the `tools_attached` event, so the first message sent to the agent already has the set.
- **Afterwards**, in any state of the thread: `PUT /api/threads/{threadId}/tools` with `{"servers": [ids]}` (`putThreadTools`,
  the whole set wanted; the same set again writes nothing). What differs from what the thread has is one `tools_attached` and
  one `tools_detached`.

AG-UI says it as it says a [title](a-person-starts-sends-and-closes-a-session.md#titles), because the set is a member of `snapshot.thread` (`thread.tools`, the ids, sorted;
**no member when there are none**), and as a card, because attaching a search to a conversation is a thing that happened in it:

```
RUN_STARTED run-1
STATE_SNAPSHOT {thread: {state: "queued", title: "…", target: {…}}}
TEXT_MESSAGE_START … TEXT_MESSAGE_END                                  # the user_message
STATE_SNAPSHOT {thread: {…, tools: ["websearch"]}}                     # the tools_attached event (seq 2)
ACTIVITY_SNAPSHOT {messageId: "evt-2", activityType: "vymalo.tools", content: {attached: ["websearch"], at}}
SUBAGENT_STARTED …
```

- **A live viewer** reads the snapshot and the card where the event is in the log (inside the open run), or in a producer-initiated
  run of its own, `run-<seq>`, that holds both and closes as the thread's state closes a run (the web drops a run that holds
  nothing else).
- **A viewer that connects later** reads the *whole replay* with the set as it was at each event: a snapshot before the first
  attach says no `tools`. The preamble that re-opens an open run at a cursor says the set at the cursor.
- **The set belongs to the conversation**: a new job keeps it (`job_started` does not clear it), and a fork has the servers its
  copied log left attached, minus those its agent may not use, which the fork's own log detaches (its first events).
- **Ids only.** The card, the snapshot and the events hold no name, no URL and no credential: the screen knows each server's name
  and icon from `GET /api/tool-servers`. What the agent is told is [`attached`](../thread-tools-v1/the-message.md#the-attached-member) of its
  message.
- **An agent whose card does not list `thread-tools/v1`** is told nothing; the set is still the thread's, and the screen says
  before the person sends that this agent cannot use it (the capabilities document, `custom`).

`activityType: "vymalo.tools"` has `content: {attached?: [id], detached?: [id], at}`: one of the two members, the ids that came or
went (the schema is in [Activity contents](actions.md#activity-contents)). Goldens: `tools-attach.events.json` (a thread created with one
server, then a `PUT` that adds another and drops the first), `agui/tools-attach.agui.json` (what a live viewer reads for it).

### A relayed call is a step

A call of a relayed tool (`<server>__<tool>` on the thread's endpoint) is reported by the orchestrator as **one step**
([`steps-v1.md`](../steps-v1/3-the-report.md#6-steps-the-orchestrator-reports-itself)), so it is the same two `agent_step` events and the same
`vymalo.step` activities as any tool step ([Nested steps](the-agent-s-checks-artifact.md#nested-steps)), with what makes it recognisable:

| Member | Value |
|---|---|
| `icon` | `mcp-server:<id>`: the id of the server, which the screen resolves with the `icon` of `GET /api/tool-servers` (a `data:` URI the deployment configured, or a generic icon). Only the orchestrator may name it |
| `kind`, `label` | `tool`, `<server name> · <tool>` |
| `input` | the call's arguments, at most 4096 bytes serialized, credentials redacted ([ADR 0030](../../architecture/09-architecture-decisions.md)) |
| `output` | the result's text, at most 8 KiB (`truncated` and `bytes` say when it was cut), or the error the server gave (`error: true`) |
| `state` | `running` on the start, then `completed`, `failed` (`detail` the public error, no credential) or `canceled` |
| `id`, `path` | `tool-<the agent's call id>` (one id for the retries of one call), nested under the agent's own step when the agent named it (`parentStepId`), else at the top; attributed to the subagent of the agent whose call it is |

```
SUBAGENT_STARTED …                                                      # the agent that made the call
ACTIVITY_SNAPSHOT {messageId: "evt-4", activityType: "vymalo.step", content: {id: "tool-<call id>", kind: "tool", label: "Web search · echo", state: "running", icon: "mcp-server:websearch", input: {…}, path: [], at, startedAt}}
ACTIVITY_SNAPSHOT {messageId: "evt-5", activityType: "vymalo.step", content: {…, state: "completed", output: {text: "…"}}}
```

An agent does not report a step of its own for such a call (the tool says `reportsStep: true`), so the screen draws it once.
Goldens: `tools-relay.events.json` (a thread created with a server attached, the agent's call of its tool, one step
`running` → `completed`), `agui/tools-relay.agui.json` (what a live viewer reads for it).
