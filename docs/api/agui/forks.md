# AG-UI binding: Forks

This page is part of [AG-UI binding](../agui.md).

## Forks

*Built 2026-10-01 ([ADR 0029](../../architecture/09-architecture-decisions.md)).* A fork is a new thread whose log is a
copy of its parent's events up to a cut, then a `thread_forked` event, then its own life
(`POST /api/threads/{threadId}/fork`, `forkThread` in the [contract](../../../orchestrator/schema/chat.cstack)). Nothing new is needed to read the
copy: it is a log, and the projection folds it like any other. What a viewer of a fork reads is therefore **the
parent's frames up to the cut, with the parent's ids and resume points, then the marker**:

```mermaid
sequenceDiagram
  accTitle: Interaction: forks
  participant W as Screen
  participant C as Connect stream
  participant R as Run route
  W->>C: GET /agui/threads/{fork}/connect
  C-->>W: the copied events as frames: runs, messages, cards, ids and resume points of the parent
  C-->>W: RUN_STARTED run-N, ACTIVITY_SNAPSHOT fork-N (vymalo.fork), STATE_SNAPSHOT done + forkedFrom, RUN_FINISHED
  W->>R: POST /agui/agents/{agent}: the messages it holds (the copy's ids) and one new message
  R-->>W: 200: the message starts job n+1 on the fork, no 422 for an id the copy has
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: forks
  [*] --> Copied: the parent's events 1..cut, as projected
  Copied --> Done: thread_forked (the open run is cancelled, the job and the catalog are forgotten)
  Done --> Queued: the next message (job n+1), or the replacing message of an edit
  Queued --> [*]: as for any thread
```

- **The marker** is a run of its own, `run-<seq of the thread_forked event>`, holding one `vymalo.fork` activity
  (`fork-<seq>`, not attributed to a subagent; [its content](actions.md#activity-contents)), the `STATE_SNAPSHOT` and the run's end.
  A screen draws it as a divider ("forked from …") and drops the run as it drops any run with nothing else in it.
- **`thread.forkedFrom`** (`{threadId, seq, kind}`, the shape of `Thread.forkedFrom`) is in every `STATE_SNAPSHOT` from the
  marker on, and not in the ones before it, which are the parent's. The parent is a thread of the same owner. The id stays
  in the snapshot when the parent is deleted later (the fork is whole); the resource API's `Thread.forkedFrom` then drops
  it, so a screen links to the parent only when the thread it holds still says it.
- **The title** is the parent's as it was when the fork was made, from the marker on (`thread_forked.title`); the snapshots
  of the copy before it say the thread's current title, as in any replay ([Titles](a-person-starts-sends-and-closes-a-session.md#titles)), and a rename of the fork
  after the marker is an event like any other.
- **A fork is a finished job.** Its state is `done` and its job number the newest the copy started, so the next message
  starts the one after it (`jobNumber` in its first snapshot, `vymalo.job` after the message, as in
  [`followup.agui.json`](../examples/agui/followup.agui.json)). A question the parent was waiting on when it was cut is not an
  interrupt of the fork: a `resume` for it is ignored with a warning, as on any thread that is not blocked, and the
  message that comes with it starts the next job. A card of the copy has no surface to act on: an action on it is a 422.
- **The ids of the copy are known.** Every message, activity and run id the copy holds is one the fork holds, so a screen
  that goes on with the messages it was shown sends them back and the run is accepted (reconciliation by id; one more
  user message is the new one). The marker's own id, `fork-<seq>`, is among them.
- **The UI catalog starts empty.** The projection forgets the catalogs the copy recorded, so `thread.uiCatalog` is absent
  from the marker on and the first message that carries one sends it in full (ADR 0023): the fork's agent has been sent none.
- **An edit** (`kind: "edit"`) is the same copy up to just before a person's message, then `thread_forked`, then the
  replacing message in the same commit: the frames above, then the new run (`user_message`, `job_started`, the agent's
  events) with `jobNumber` and `forkedFrom` in every snapshot.
- **Regenerate the last answer** is an edit of the person's message that began the newest turn with its own words and no
  `tier`; the recipe, and when a client should not offer it, is in `forkThread` of the [contract](../../../orchestrator/schema/chat.cstack).

### A fork made with its first message

*Built 2026-10-03, backend ([ADR 0042](../../architecture/09-architecture-decisions.md), decisions 8 and 9); the web draft is a
later pull request.* "Fork from here" and "Continue with another agent" open a draft that writes nothing. The fork exists from
the first message, which is sent as a run that creates its thread: the consumer mints `threadId` as for any new thread and adds
`forwardedProps["vymalo.fork"] = {from, after}`. `messages` holds the one new message, and `agentId` is the agent that
answers, the parent's or another.

```mermaid
sequenceDiagram
  accTitle: Interaction: a fork made with its first message
  autonumber
  participant W as Screen (fork draft)
  participant R as Run route
  participant A as Application
  participant S as Store
  W->>R: POST /agui/agents/{agent}: threadId (minted), one message, vymalo.fork {from, after}
  R->>A: fork_and_send (thread.write on from, agent.invoke on the agent)
  A->>A: the cut, the message, its mentions and catalog checked
  A->>S: one transaction: the thread, events 1..=cut, thread_forked, the message, job_started, the delegation
  S-->>A: the fork, queued
  R-->>W: 200: RUN_STARTED of this run, the agent's events, RUN_FINISHED
  W->>R: the same request again after a lost response
  R-->>W: 200: attached to that run, nothing written
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a fork made with its first message
  [*] --> Absent: the draft is open, nothing exists
  Absent --> Absent: refused (404, 409 turn_open, 422, 400): nothing was written
  Absent --> Forked: the run is accepted: the fork and its message in one commit
  Forked --> Forked: the same request again (the same from, after and runId): attach, no second message
  Forked --> [*]: as for any thread
```

- **One transaction.** The copy of the parent's events up to the cut (the parent's files copied to the fork's keys first,
  [ADR 0032](../../architecture/09-architecture-decisions.md)), `thread_forked`, the message (a `ui_catalog`
  before it when the run carries one) and `job_started`, with the delegation, are written together or not at all, so a refused
  or failed run leaves no thread. The fork is `queued`, and its agent is told the conversation it continues with the message in
  front ([ADR 0029](../../architecture/09-architecture-decisions.md), decision 5).
- **Who may.** `thread.write` on `from`, which must be the caller's own thread (else 404, as everywhere), and `agent.invoke` for
  the run's `agentId`. `vymalo.mentions` are checked against that agent as for any first message; `vymalo.uiCatalog` is checked as
  for a first message, and sent to the agent in full (a fork's catalog ledger starts empty).
- **The cut.** `after` is any event of the turn to copy, as for `forkThread`: an event outside the log is **422**; a turn that
  is still going on is **409** with `code: turn_open`.
- **Where the response starts.** At the `RUN_STARTED` of this run, never in the copied turns: they are folded and not written,
  so the response is the same as a run that creates an ordinary thread. A client that was shown the parent opens the fork with
  `connectThread` when it wants the copy's frames.
- **A resend.** The member is read on the run that creates the thread. A thread that has `threadId` already answers it only
  when it is a fork of the same `from`, cut where `after` cuts, whose first message has this run's `runId`: that is the fork the
  first attempt made, and the run attaches to it (as an attach does, [Run binding](run-binding.md#run-binding)) and writes no second message.
  Any other existing thread is a **409**, and one that is somebody else's a **404**. The consumer keeps the id it minted so a
  resend reuses it.

Goldens: `fork.events.json` (the second message of a finished thread edited; the fork's log), `agui/fork.agui.json`
(what a viewer of that log reads), `agui/connect-fork.agui.json` (a viewer that connects to the fork over HTTP),
`fork-blocked.events.json` and `agui/fork-blocked.agui.json` (a thread waiting for an answer, forked as it is, and the
next message), `agui/connect-fork-blocked.agui.json` (a screen goes on in the fork with the messages it holds: the run is
accepted) and `agui/run-fork.agui.json` (the response of such a run). [`examples/README.md`](../examples/README.md) says what
each holds.

## Mentions

**Built** (2026-10-02, [ADR 0026](../../architecture/09-architecture-decisions.md), MVP slice 10, orchestrator
side; the composer is a later pull request). The contract, with the offsets, the checks and what the addressed agent is
sent, is [`mentions-v1.md`](../mentions-v1.md); this section says what the AG-UI binding does with it.

- **In:** `forwardedProps["vymalo.mentions"]` on the run that carries the message (the [inbound table](reasoning.md#inbound-ag-ui--core-input)).
  The references are the person's, read as sent: the label is the text at its offsets, **UTF-16 code units**, and the
  orchestrator never rewrites the text.
- **Log:** `user_message.mentions`, the references exactly as sent, written only after the checks. A message sent while a job
  runs adds its mentions to that job's set of mentioned agents (the agents the addressed agent may ask); a Stop & send carries
  them to the next job, with their offsets moved by what stands in front of the message in the joined text.
- **Out:** `TEXT_MESSAGE_START.metadata["vymalo.mentions"]` of the user message, the same array, so a screen draws the chips
  from the offsets and the labels it already has. The label is the person's text and the agent's name is not in it: a screen
  that wants the name looks the agent up by `agentId` in the agent list.
- **To the agent:** only when its live card lists `mentions/v1` (the capabilities document says so under `custom`, so the
  composer can warn before sending); any other agent is sent the text as it is.

```
POST /agui/agents/plain   forwardedProps: {"vymalo.mentions": [{"agentId": "coder", "label": "@coder", "start": 3, "end": 9}]}
                          messages: [{role: "user", content: "😄 @coder look at the build"}]      # the emoji is 2 UTF-16 code units
TEXT_MESSAGE_START {messageId, role: "user", metadata: {"vymalo.actor": {...},
                    "vymalo.mentions": [{"agentId": "coder", "label": "@coder", "start": 3, "end": 9}]}}
```

## Access tier

**Built** (2026-10-11, [ADR 0061](../../architecture/09-architecture-decisions.md),
orchestrator and web). The contract, with the card, the activation, the agent's duties and the refusals, is
[`access-tier-v1.md`](../access-tier-v1.md); this section says what the AG-UI binding does with it.

- **In:** `forwardedProps["vymalo.tier"]` on the run that carries the message (the [inbound table](reasoning.md#inbound-ag-ui--core-input)).
  The person picks it for each message; the web remembers the pick in the browser and sends it with every message of the thread.
- **Log:** `user_message.tier`, the tier the message was sent under (named, continued from the job or decided for a capped role), written only after the checks; `user_message.tierCap` when a cap applied and the agent's card offered no tier then (the dispatcher decides the tier from the live card at every send); `mentions[].tierCap`, the person's cap on a mentioned agent; and `ui_action.tier` / `ui_action.tierCap`, what an action went out under. The agent's echo is `agent_status.data.tier`.
- **Out:** `TEXT_MESSAGE_START.metadata["vymalo.tier"]` of the user message, so a reload and another tab show the badge. A run
  does not hear its own message back, so it is on the connect stream and on a later load of the thread.
- **Capabilities:** `custom["https://agents.vymalo.com/a2a/extensions/access-tier/v1"] = {tiers, default, maxTier?}` while the live
  card lists the extension with well-formed `params` (see [Capabilities document](reading-a-shared-thread.md#capabilities-document)); `maxTier` is the highest
  tier the person asking may use **of this agent**. The web draws its chip from it.
- **To the agent:** only when the live card read at the send still honours the tier; any other agent is sent the message it always
  was. What the orchestrator sends on the thread's behalf (the gate's rework, the delegation of an A2UI action, an answer to a
  blocked job) goes under the tier of the person's last message of the job, so the web sends nothing for them; an answer or an
  action given without a tier continues the last choice, capped by the person's role and rounded down to what the card honours
  ([`access-tier-v1.md`](../access-tier-v1/5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents)).

```
POST /agui/agents/coder   forwardedProps: {"vymalo.tier": "plan"}
                          messages: [{role: "user", content: "look at the build"}]
TEXT_MESSAGE_START {messageId, role: "user", metadata: {"vymalo.actor": {...}, "vymalo.tier": "plan"}}
```
