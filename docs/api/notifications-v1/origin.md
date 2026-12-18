# Push notifications (v1): where one comes from

Part of [Push notifications (v1)](../notifications-v1.md). Nothing outside the log makes a push. After a commit of a thread's log, the application asks the pure fold ([`orch_core::fold_notifications`](../../../orchestrator/crates/core/README.md)) what the commit's events say, and tells it. The fold does no I/O: the reads and writes are `App::notify_after_commit`.

| The log shows | The person is told | Expires |
|---|---|---|
| A form, confirm or credential waits (`input_required`, `auth_required`) | `needs_you`, `count` is what waits | 24 h |
| A team's hand-off waits (`handoff_proposed`) | `needs_you` | At `expiresAfter`, at most 24 h |
| The job ended `done` or `failed`, or opened a pull request | `done`, `failed`, `pull_request` | 6 h |
| The person answers (an action, a message, a hand-off decision) | Nothing: the pending `needs_you` is superseded | |

The person's own act and own cancel make nothing. A child thread's end makes nothing, because its parent's does. A child's wait does.

**Once per event.** The store keeps one notification per `(thread, cause, kind)`, `cause` being the event's `seq`. A row's id is a function of the notification and the device. A failure of the notification store is logged and never fails the commit. A crash between commit and telling loses that push, and the wait is still in the thread.

[Presence](presence.md) keeps a device that shows the thread quiet.
