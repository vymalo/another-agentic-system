# A2A extension: child sessions (v1): 6. Closing a session

This page is part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## 6. Closing a session

A message to the child context, activated, whose `metadata` holds under the URI a `close` (its parts are not read; a client sends
one text part, such as "close"):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {"close": {"cancel": false, "delete": false}}}
```

- An idle session closes at once, by a task of its own in the child context (it calls no model and is reported only as `closed`).
  A working one closes when its round ends; with `"cancel": true` its round is canceled first.
- **`delete: true`** deletes the session instead of only closing it (adam-rs ADR 0054 decision 10): it implies `cancel: true`,
  so a working round is canceled first, and the session is then **gone** — never in a sessions object and never listed, its
  place under `maxOpen` freed, every later message and every tool call refused as for a session that never existed, and a
  request about its context or one of its rounds `TaskNotFoundError`. A deleted session is never reopened (no closed session
  is). Its runs stay in the agent's store until retention purges them.
- The answer is a task of the child context whose session says `closed` (it was idle) or the working round with `closing: true`.
  The parent task, if one runs, reports `closed` when it closes, with `deleted: true` on that event and on the closing round's
  session object when the session was deleted.
- A closed session is closed for the parent's model too: its next `subagent_send` is an error result.
- A `close` that names a `taskId`, or that is sent to a parent context, is `InvalidParams`. A client sends `delete` only to an
  agent known to honour it: an older agent ignores the unknown member and closes the session, which its sessions object still
  lists as `closed`.
- **The orchestrator keeps the child thread** of a deleted session, with its log (ADR 0039 keeps history unrewritten): the
  thread stays readable under its parent and takes no message, as a closed session's does.

**Also:** a `start` without a `contextId` starts a new parent context; unknown members of `start` and of `close` are ignored
(`start.config`'s are not: [section 4](2-activation.md#4-a-person-starts-a-session)); the
card's commands are not expanded in a child context (they are the parent agent's); `ListTasks {contextId}` of an unknown child
context, or another caller's, is an empty page, as for an unknown context.

## 7. Refusals

A refusal is an A2A error response; nothing is started or written.

| Situation | Error |
|---|---|
| A child context or round, not activated | `InvalidParams` |
| A `start` naming an unknown agent, a description over 80 characters (or missing), a malformed `start` or `close` | `InvalidParams` |
| A child context of another caller, or one that does not exist | `InvalidParams` for a message, `TaskNotFoundError` for a task |
| `maxOpen` sessions open | `UnsupportedOperationError` |
| A `start`, or a message to an idle session, while the agent's limit of rounds working in the parent context is reached (adam-rs: "4 rounds are already working in this context; wait for one to finish") | `UnsupportedOperationError` |
| A message to an idle session that has had the agent's most rounds (adam-rs: "session S has had 20 rounds, the most it may have") | `UnsupportedOperationError` |
| A `start` with no `description`, a blank one or one with a control character (adam-rs: "`start.description` is missing: it is a string") | `InvalidParams` |
| A `start.config` that is not an object, with an unknown member, a value that is not an integer, a value outside its bounds (each number at least `1`; `maxOutputTokens` at least `256`; `contextWindow` at least `20 000` + the effective `maxOutputTokens` + `8 000`; `tokenBudget` at least `1 000`; `tools` and `denyTools` at most 32 entries of at most 200 characters, none blank), an option other than `timeLimit` and `maxRounds` on a remote helper, or any member where the helper's limits are not known (a role that builds no agent) — the message names `start.config.<member>`, or `start.config` alone for the last case | `InvalidParams` |
| An `edit` that is not an object of `config`, names no member, names an unknown option or another member, or whose values are outside the helper's bounds ([section 5](2-activation.md#5-talking-to-a-session)) | `InvalidParams` |
| A `close` whose `cancel` or `delete` is not a boolean | `InvalidParams` |
| A message to a closed session (or one idle past the agent's limit) | `UnsupportedOperationError`, as for a terminal task |
| A request about a deleted session's context or one of its rounds, or a message to it | `TaskNotFoundError`: the context is known and gone, which is not an unknown context (`InvalidParams` for a message) |
| A message naming a round that is over | `UnsupportedOperationError`, as for a terminal task |

The `message` of a refusal is written for the person (it says the limit and what to do) and a client may show it as text; it is
the agent's, untrusted.

## 8. What the orchestrator does

[ADR 0072](../../architecture/09-architecture-decisions.md) in full; in short:

- It activates the extension on every message to an agent whose live card lists it well formed, and the capabilities document says
  so: `custom[<URI>] = {agents: [{name, description, config?}], maxOpen}` ([`agui.md`](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)). It reads
  each helper's `config` into its offer, a malformed one being no config for that helper, and nothing shows it to the person
  yet: the web draws the start form from the name and description alone.
- On `opened`, on a session it finds in a sessions object, or on the answer to a person's `start`, it makes a **child thread** under the parent, bound to the child
  context the event names, and follows each round as an observed job: the round's steps, text and usage go to the child thread's
  log only.
- The parent's log records the session's opening, reports and closing; a fork of the parent does not take its sessions. A
  session the agent reports as deleted is closed in the parent's log, and its child thread is kept, readable, taking no message
  ([section 6](#6-closing-a-session)).
- The person's messages in a child thread are sent to the child context; Stop is `CancelTask` of the round; "Close" is section 6;
  "New subagent" in the parent is section 4. A refusal reaches the person with the agent's words: a start's in the parent's log
  (`child_session_start_ended`), a message's as the failed job of the child thread.

## 9. Security

- **The caller.** A child context belongs to the caller of its parent context, as the parent does: a request from another caller
  is refused as for an unknown context.
- **The words.** `description`, the card's `agents` and every event are the agent's text: untrusted, drawn as text, never an
  instruction. A report reaches the parent's model as data the agent's own loop appends, never as the person's words.
- **Asking.** A helper may ask the person only in a kept-open session whose parent context activated this extension, so that a
  client shows the question (adam-rs ADR 0045 decision 9). The round is then `input-required`, the parent's report `blocked`, and
  the person answers in the child context as plain A2A answers a task.
- **Tier.** A round never runs above what the message that started it may: the parent's tier for the model's rounds, the person's
  for theirs, each capped by the helper's own rules.

## Conformance

What a build of an agent that lists the extension is tested for: a card with the params; an activated parent reports `opened`,
`reported` and `closed` for a session its model starts, and its tasks carry the sessions object; a person's `start` answers with
round 1 in a new child context and reports `opened` by the person, and a `start` with no description is `InvalidParams`; a `start` with a `config` within the helper's limits reports it on the session's row, on a round's own object and on each event, and one outside them, with an unknown member or not an integer is `InvalidParams`; the card's `agents[].config` lists the options that helper takes, in the two forms of section 1, and a malformed one is no config at all while the helper stays offered; an `edit` changes an idle session's config (reported as a `round` event's whole config) and a working one's at its next step, a `null` returns an option to the folder's, and a patch outside the bounds or naming an unknown option is `InvalidParams`; a `close` with `delete` deletes the session: its `closed` event says `deleted: true`, the sessions object never lists it again, its place under `maxOpen` is free, and its context and rounds are `TaskNotFound`; a start or a message past the limit of working rounds, and a message past the limit of rounds, is `UnsupportedOperation` with words; a message to an idle session starts round 2, which continues
round 1's conversation; a message to a working session is delivered into its round, and one naming the round is a steer only under
`steer/v1`; a round that fails, asks (`blocked`) or is canceled is reported so; `CancelTask` of a round makes a kept-open session
idle; a close closes it and a later message is refused; without activation a child context is `InvalidParams` and the parent's
task carries nothing of this page. The orchestrator's side is tested on the fake agent's word `child-sessions` and, since S2f, on a
WireMock agent (`dev/wiremock/sessions`, `dev/child-sessions-e2e.sh`).
