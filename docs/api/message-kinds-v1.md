---
sidebarTitle: "Message kinds (v1)"
---

# Message kinds (v1): what a person typed and what came in the background

- **Status:** built in the orchestrator.
- **Covers:** the kind and the source of a message, and where a client reads them. It also covers how an old log reads and the kind of a thread.

## The rule

Every message in a thread has a kind. A message a person typed is `user`. Any other message is `background`, and it has a source.

| Kind | Source | What it is |
|---|---|---|
| `user` | none | A message a person typed. |
| `background` | `notification` | A notification, such as a GitHub delivery. |
| `background` | `actor` | A message from another actor, such as another agent. |
| `background` | `task_result` | The result of a background task or a sub-agent. |

A client shows a `user` message as the person's own. It shows a `background` message discreetly: on the same side, but not as something the person said.

## Where a client reads it

On the `TEXT_MESSAGE_START` of the message, in `metadata`:

| Key | Value |
|---|---|
| `vymalo.kind` | `background`. The key is absent for a `user` message: no key reads as `user`, as no `vymalo.origin` reads as the chat. |
| `vymalo.source` | `notification`, `actor` or `task_result`. Present for a `background` message only. |
| `vymalo.hook` | Where a `notification` came from: `{repository, number?, event}`. Present only when the origin is known. |

The log's `user_message` event carries `source` in its `data` when the message is background. Without it, the reader derives the source as below.

## Where a notification came from

A client can label a notification as "GitHub, comment on #12" from `vymalo.hook`:

```json
{"vymalo.kind": "background", "vymalo.source": "notification",
 "vymalo.hook": {"repository": "owner/name", "number": 12, "event": "comment"}}
```

| Member | Meaning |
|---|---|
| `repository` | The repository as `owner/name`. |
| `number` | The issue or pull request number. Absent when the event has none. |
| `event` | `issue`, `pull_request` or `comment`. |

The names and meaning are those of `HookOrigin` on `Thread.hook`. The member describes the delivery that wrote this message. It does not describe the first trigger of the thread, because one thread can receive several deliveries. The first message of a run can be a comment and a later one a review, and each says its own.

The member holds no body text and no sender. A repository name that is not `owner/name` is never shown: the member is left out. The log's `user_message` event carries the same `hook` in its `data`, so a replay gives what the live stream gave.



A message written before the kind existed is read the same way, with no backfill and no row rewritten:

| The message | It reads as |
|---|---|
| Its idempotency key starts with `github-app:` | `background`, `notification` |
| Its actor is an agent | `background`, `actor` |
| Anything else | `user` |

A message written now by a GitHub delivery stores `source: notification`, so a reader needs no key.

A notification written before `hook` existed stores no origin. A reader derives one only when it is certain: the first message of a GitHub run takes the run's own `hook`, because one delivery made both. Any later old notification has no `vymalo.hook`. No row is rewritten.

## Which paths write a background message today

- A GitHub delivery writes `notification`, in a GitHub run's first message and in every later one.
- `actor` and `task_result` have no writer yet. A sub-agent's result reaches its parent as a session event, not as a message. The values are part of the contract now, so a client can map them before a path appears.

## The kind of a thread

A thread is `direct` when a person started it and `github-run` when a GitHub trigger did. The first trigger decides, and `hook` on `Thread` is the marker: `hook != null` is a `github-run`. `listHookThreads` lists the GitHub runs. `Thread` has no separate `kind` member.
