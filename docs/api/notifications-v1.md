# Push notifications (v1)

- **Status:** contract proposed 2026-11-19 by [ADR 0077](../architecture/09-architecture-decisions.md)
  (accepted, the owner's decision: in R1, self-hosted delivery). **Built so far:** the intents of the log (slice N1), and the ports with their in-memory stores and
  testkits (slice N2). The stores are built (slice N3a): `NotificationStore` is a supertrait of `ThreadStore`, with Postgres and SQLite implementations. So is the Web Push sender
  (slice N4, `orch-push-webpush`, feature `push-webpush`). **The devices of a person** are built too (slice N3b). They are the procedures `listMyDevices`, `registerDevice` and `deleteDevice`, the
  [`push`](config/push.md) configuration and `notifications` in `getConfig`. **The dispatcher that sends is built too** (slice N3c). It has the `notify` outbox row, the presence of a stream, the retries and the expiry. It also drops a device that a push service calls gone. **The settings and the test push are built** (slice N3d): `getNotificationSettings`, `putNotificationSettings`, `getThreadNotifications`, `putThreadNotifications` and `sendTestPush`. **The web client is built** (slice N9, below). **The notifications of the log are built:** the commit of a thread's log tells what the fold says, and `GET /api/me/notifications/{id}` (`getNotification`) reads one back. **Not built:** ntfy and APNs, the rotation of `push.addressKey` and `PATCH` of a device. The connect stream reads `X-Vymalo-Device`, and the procedure `connectThread` carries it as the optional argument `deviceId`. The names, limits and timings
  below are the ADR's proposals; this page follows what is built. Epic: [#384](https://github.com/vymalo/another-agentic-system/issues/384).

A push tells a person's device that a thread of theirs waits for them or ended. It never carries what the thread
says. The log is the truth; a push is a hint to open the app.

## Constants

| Name | Value (proposed) | What |
|---|---|---|
| Devices per person | 10 | the eleventh `POST /api/me/devices` is `409 too_many_devices` |
| Payload | at most 4096 bytes, encrypted | what a push service must accept (RFC 8291 §4, *verified 2026-11-19*) |
| Presence lease | 45 s, renewed every 20 s | how long an open connect stream keeps a thread quiet on its device |
| `needs_you` expiry | what waits expires, or 24 h | a push is never sent after it |
| `done` expiry | 6 h | |
| Retries | from 15 s, doubling, at most 10 min, at most 8 attempts | `Retry-After` wins when it is longer |

## Kinds

`kind` is a closed set. A client that meets a kind it does not know shows a generic text and opens the thread.

| `kind` | Class | When |
|---|---|---|
| `needs_you` | `needs_you` | a form or confirm, a credential, a hand-off approval or a gate waits for the person |
| `checkpoint` | `needs_you` | an agent-team checkpoint ([ADR 0074](../architecture/09-architecture-decisions.md)) |
| `over_limit` | `needs_you` | the run is parked over the person's limit |
| `done` | `done` | the job ended `done` |
| `pull_request` | `done` | the job ended and opened a pull request |
| `failed` | `done` | the job ended `failed` |
| `cancelled` | `done` | the job was cancelled from another device |
| `test` | none | `POST /api/me/devices/{id}/test` |

A newer push of the same thread and class replaces the older one on the device.

## What a push carries

| Channel | The device receives |
|---|---|
| Web Push, UnifiedPush (encrypted to the device, RFC 8291) | `{"v": 1, "id": "<notification id>", "kind": "needs_you", "thread": "<thread id>", "count": 2}` |
| APNs | `{"v": 1, "id": "<notification id>"}` with `mutable-content`; the app's notification service extension reads the rest from `GET /api/me/notifications/{id}` |
| ntfy | a fixed title for the `kind` in the person's language, the count, and a link to the thread; never a title of the thread or a word of it |

Never in a push: a message, a thread's title or description, a tool's input or output, a secret, an agent's name.

## The routes, in short

The routes are served as [CrateStack procedures](chat-rpc.md), not as REST ([ADR 0133](../architecture/09-architecture-decisions.md)): the paths below are the handlers behind them.
**Built:** `GET /api/me/devices` (`listMyDevices`), `POST /api/me/devices` (`registerDevice`), `DELETE /api/me/devices/{id}` (`deleteDevice`), the test push (`sendTestPush`) and the settings
(`getNotificationSettings`, `putNotificationSettings`, `getThreadNotifications`, `putThreadNotifications`). `GET /api/me/notifications/{id}` (`getNotification`) is built too. The `PATCH` route is not built. `GET /api/config` is the procedure `getConfig`, whose answer gains `notifications` ([the configuration](config/push.md)).

Every route needs a signed-in person and `thread.read`. A device, a setting or a notification of another person is
`404`, whoever asks. A deployment with no channel configured answers every route below `404 notifications_disabled`.

| Route | Body | Answer |
|---|---|---|
| `GET /api/me/devices` | | `{devices: [{id, channel, platform, label, createdAt, lastPushAt}]}`: never an endpoint, a key, a token or a topic |
| `POST /api/me/devices` | `{channel: "webpush" \| "unifiedpush" \| "ntfy" \| "apns", platform: "web" \| "android" \| "ios" \| "desktop", label, subscription?: {endpoint, keys: {p256dh, auth}}, token?}` | `201 {id}`; for `ntfy`, also `{topic, server}` once, for the ntfy app to subscribe to. The same endpoint or token again is the same device |
| `PATCH /api/me/devices/{id}` | `{label?, subscription?}` | `200`: a renamed device, or a rotated Web Push subscription (`pushsubscriptionchange`) |
| `DELETE /api/me/devices/{id}` | | `204`: consent withdrawn for that device |
| `POST /api/me/devices/{id}/test` | | `202`: one push of `kind: test` (`sendTestPush`). Sent now, in one try, with no `thread`, and kept for 60 s for an offline device. At most five in a burst, then one every 12 s, per person and per process: `429 rate_limited` with `Retry-After`. `409 no_sealed_address`, `409 device_gone` (the device is removed), `409 push_refused`, `422 channel_unavailable`, `503 push_unavailable` |
| `GET`, `PUT /api/me/notification-settings` | `{level: "all" \| "needs_you" \| "off", language?: "en"}` | the person's level, `all` until they change it (a new device starts at `all`, the owner's decision), and the language of ntfy's fixed text, `en` (the only one). `PUT` replaces both and answers them. `422 invalid_level`, `422 invalid_language` |
| `GET`, `PUT /api/threads/{id}/notifications` | `{level: "all" \| "needs_you" \| "off" \| "inherit"}` | the thread's own level, `inherit` until set. `PUT` answers the level kept. `422 invalid_level`. A thread that is not the caller's is `404` |
| `GET /api/me/notifications/{id}` | | `{id, kind, thread, count, at}` (`getNotification`): the caller's own, and never a word of the thread. `404` for another person's, for one that never was, and after it expired: the three are one answer |
| `GET /api/config` | | gains `notifications: {channels: [...], vapidPublicKey}` |

An endpoint must be `https` and pass the egress guard of
[ADR 0046](../architecture/09-architecture-decisions.md) (no private address),
else `422 invalid_endpoint`. Endpoints, keys, tokens and topics are sealed and never returned.

**Where an address lives (the owner's decision of 2026-12-12).** The application seals the address in the secret store, under the key `device:<id>`.
The notification store keeps only a keyed digest of `(person, channel, address)`. It uses the digest to tell that an address is registered already. The notification store never sees an
address. A registration writes the device first and seals second, so a device with no sealed address is one the dispatcher drops. A removal erases the sealed address first. Erasing an account erases the sealed addresses
of its devices, then the rows.

## The Web Push request

The `webpush` and `unifiedpush` channels send one `POST` to the device's endpoint. The body is the payload above,
encrypted with `aes128gcm` (RFC 8291) and padded to a multiple of 256 octets. The headers:

| Header | Value |
|---|---|
| `Content-Encoding` | `aes128gcm` |
| `TTL` | the push's lifetime in seconds |
| `Urgency` | `high` for `needs_you`, else `normal` (RFC 8030) |
| `Topic` | 32 characters, a keyed hash of the thread and the class; the same thread and class collapse on the device |
| `Authorization` | `vapid t=<token>, k=<public key>`: an ES256 token for the endpoint's origin, valid 12 hours (RFC 8292) |

A `201` is delivered. A `404` or `410` drops the device. A `408`, `429`, `5xx` or a failed connection is retried, after
`Retry-After` when it is in seconds. Any other status is not retried. The sender judges the endpoint again with the egress
guard, at the connection, and sends nothing to a private address.

## Presence

A client that shows a thread opens `GET /agui/threads/{id}/connect` with the header `X-Vymalo-Device: <device id>`. While
the stream is open, that device gets no push for that thread. The person's other devices still get one: each device is judged on its own (the
owner's decision). A device id that is not the caller's is ignored. The stream holds the lease while it is open and ends it when it closes. The lease lives in the
notification store, not in a process, so the stream and the dispatcher may be on different replicas. The web
client closes its stream when the page has been hidden for 30 s, and catches up on return with the history read
([`history.md`](history.md)).

The web calls the stream as the procedure `connectThread` ([ADR 0133](../architecture/09-architecture-decisions.md)). It takes the optional argument `deviceId`, which
[`orch-rpc`](../../orchestrator/crates/rpc/README.md) sends as the header `X-Vymalo-Device`, as it sends `lastEventId` as `Last-Event-ID`. `server.cors` allows that header.

## Where a notification comes from

Nothing outside the log makes a push. A commit of a thread's log is stored. Then the application asks the pure fold
([`orch_core::fold_notifications`](../../orchestrator/crates/core/README.md)) what the events of that commit say, and tells it.
The fold does no I/O. The reads and writes are the application's (`App::notify_after_commit`).

| The log shows | The person is told | Expires |
|---|---|---|
| a form, a confirm or a credential waits (`input_required`, `auth_required`) | `needs_you`, `count` is what waits | 24 h |
| a team's hand-off waits (`handoff_proposed`) | `needs_you` | when the hand-off expires (`expiresAfter`), at most 24 h |
| the job ended `done` or `failed`, or opened a pull request | `done`, `failed`, `pull_request` | 6 h |
| the person answers (a surface action, a message of theirs, the decision of a hand-off) | nothing: the pending `needs_you` of the thread is superseded | |

Some quiet rules need no device. The person's own act and their own cancel make nothing. The end of a child thread makes nothing, because its
parent's does. A child's wait does make one. **A thread open on a device** is judged when the push is sent (see the dispatcher below).
The device that shows the thread gets none, and the person's others do.

**Once per event.** The store keeps one notification per `(thread, cause, kind)`, and `cause` is the `seq` of the event.
A row's id is a function of the notification and the device. A commit that wrote no wait, no end, no pull request and no answer reads nothing.
A failure of the notification store is logged and never fails the commit: the log is the truth, and a push is a hint.
A crash between the commit and the telling loses that push, and the wait is still in the thread.

## The dispatcher

One `notify` outbox row is one push of one notification to one device. It holds two ids and nothing else. It is unordered: it waits for no delegation of
its thread. When the row is worked the dispatcher reads, in this order, and stops at the first that ends it:

| It finds | Logged outcome | The row ends |
|---|---|---|
| no sender in this process | `failed` | skipped |
| the thread, the device or the notification gone, or the notification expired | `expired` | skipped |
| the notification superseded, or the person's level now says no | `superseded` | skipped |
| the device has the thread open | `quiet` | skipped |
| no sealed address for the device: the device is dropped | `gone` | skipped |
| `404` or `410` from the service: the sealed address and the device are dropped | `gone` | skipped |
| `201` | `delivered` | delivered |
| `408`, `429`, `5xx`, a failed connection, or a secret store that is down | `retry` | pending again |
| any other status, or the eighth try | `failed` | dead |

A row is written for a device in two cases together. The level of the thread (its own, or the person's) must want the class of the notification. The deployment must have a sender for the
device's channel. The id of the row is a function of the notification and the device, so the same notification told twice writes each row once.

The retries are those of the table of constants. `Retry-After` wins when it is longer. A retry that would fall after the expiry is not made. The `TTL` of a push is what is left of the notification's
life, at least one second.

## The client recipe

1. Ask the OS or the browser for permission only after the person meets a first wait, never on first open.
2. Web: register a service worker, read `vapidPublicKey` from `GET /api/config`, call `PushManager.subscribe` with
   `userVisibleOnly: true`, then `POST /api/me/devices`. Android: register with the person's UnifiedPush distributor
   and post its endpoint and keys. iOS: post the APNs device token at each launch.
3. On a push, build the title from `kind` in the UI language, use `thread` and `kind` as the notification's tag, and
   open the thread on a tap. With the id alone, read `GET /api/me/notifications/{id}` first.
4. A push may arrive twice: key on `id`.
5. A setting changed or a device removed takes effect for the next push.

### The web client

The web follows the recipe with these choices:

- **The prompt.** A banner above the thread offers "Turn on notifications" while a thread waits for the person (an interrupt is open). It never shows on first load. "Not now" is kept in the browser. The page `/notifications` offers the same button, a test push and the person's level. The thread's own level is in the thread's menu.
- **The worker.** `push-sw.js` is a module worker at the root of the site. It shows one notification per push, with a fixed sentence for the `kind`, the `count` and no word of the thread. It reads the payload as untrusted. It drops a `kind` outside the table, a thread id that is not a plain id, and a count that is not a whole number. A push it cannot read still shows a generic notification. It keys on `id`, tags the notification with the thread and the class, and opens `/threads/<id>` on a tap. It does not read `GET /api/me/notifications/{id}`, so a payload with the `id` alone shows the generic notification.
- **The device.** The browser keeps the id that `registerDevice` gave it and a digest of its endpoint, never the endpoint. The id is the `deviceId` that `connectThread` sends as `X-Vymalo-Device`. The page registers the new endpoint and deletes the old device when the app opens and when the worker reports `pushsubscriptionchange`. It does both because `PATCH` is not built. A device that the orchestrator no longer lists is registered again.
- **The stream.** The page closes the connect stream after 30 s hidden and follows again from its last event on return.

## What the server logs

Each attempt logs the device id, the channel, the class and the outcome. The outcomes are `delivered`, `retry`, `gone`, `failed`,
`expired`, `superseded`, and `quiet` for a device that has the thread open. Never an endpoint, a key, a token, a topic or a payload.
