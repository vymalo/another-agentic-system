# push: the notification procedures

| Procedure | Handler | Does |
|---|---|---|
| `getNotification` | `GET /api/me/notifications/{notificationId}` | `{id, kind, thread, count, at}`: the caller's own, never a word of the thread; another's, one that never was and an expired one are the same 404 |
| `getThreadNotifications` | `GET /api/threads/{threadId}/notifications` | `{level}`, `inherit` until set; a thread not theirs is 404 |
| `putThreadNotifications` | `PUT /api/threads/{threadId}/notifications` | sets `all`, `needs_you`, `off` or `inherit` and answers it |

Refusals: `notifications_disabled` (404), `too_many_devices` (409, the eleventh), `invalid_endpoint` and `channel_unavailable` (422), `notifications_unavailable` (503). Settings add `invalid_level` and `invalid_language` (422). The test push adds `rate_limited` (429, `Retry-After`), `no_sealed_address`, `device_gone` (the device is removed), `push_refused` (409), `channel_unavailable` (422), `push_unavailable` (503). An endpoint must be `https` and pass the egress guard of [ADR 0046](../../../architecture/09-architecture-decisions.md), which refuses a private address.
