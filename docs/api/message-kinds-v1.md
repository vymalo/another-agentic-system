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

The log's `user_message` event carries `source` in its `data` when the message is background. Without it, the reader derives the source as below.

## Old logs: no migration

A message written before the kind existed is read the same way, with no backfill and no row rewritten:

| The message | It reads as |
|---|---|
| Its idempotency key starts with `github-app:` | `background`, `notification` |
| Its actor is an agent | `background`, `actor` |
| Anything else | `user` |

A message written now by a GitHub delivery stores `source: notification`, so a reader needs no key.

## Which paths write a background message today

- A GitHub delivery writes `notification`, in a GitHub run's first message and in every later one.
- `actor` and `task_result` have no writer yet. A sub-agent's result reaches its parent as a session event, not as a message. The values are part of the contract now, so a client can map them before a path appears.

## The kind of a thread

A thread is `direct` when a person started it and `github-run` when a GitHub trigger did. The first trigger decides, and `hook` on `Thread` is the marker: `hook != null` is a `github-run`. `listHookThreads` lists the GitHub runs. `Thread` has no separate `kind` member.
