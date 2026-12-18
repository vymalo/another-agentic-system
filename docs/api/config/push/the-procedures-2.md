# The orchestrator's configuration file: push (6 of 7)

[All parts](../push.md)

| Procedure | Handler | Does |
|---|---|---|
| `getNotification` | `GET /api/me/notifications/{notificationId}` | `{id, kind, thread, count, at}`: the caller's own notification, never a word of the thread. Another person's, one that never was and one that expired are the same 404 |
| `getThreadNotifications` | `GET /api/threads/{threadId}/notifications` | `{level}`. `inherit` until the person sets one. A thread that is not theirs is a 404 |
| `putThreadNotifications` | `PUT /api/threads/{threadId}/notifications` | Sets `all`, `needs_you`, `off` or `inherit`, and answers it |

The refusals have these codes: `notifications_disabled` (404), `too_many_devices` (409, the eleventh), `invalid_endpoint` and `channel_unavailable` (422), and `notifications_unavailable` (503). The settings add `invalid_level` and `invalid_language` (422). The test push adds `rate_limited` (429, with `Retry-After`), `no_sealed_address`, `device_gone` (the device is removed) and `push_refused` (409), `channel_unavailable` (422) and `push_unavailable` (503). An endpoint must be `https` and pass the egress guard of [ADR 0046](../../../architecture/09-architecture-decisions.md), which refuses a private address.
