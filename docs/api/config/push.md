# The orchestrator's configuration file: push

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `push`

*Built 2026-12-12 ([ADR 0077](../../architecture/09-architecture-decisions.md), slice N3b of [#384](https://github.com/vymalo/another-agentic-system/issues/384)).* The push devices of the people. The section is optional. **Without it no device can be registered.** The procedures of the devices then answer 404 `notifications_disabled`, and `getConfig` has no `notifications` member.

A device's address is a capability to push to that device. It is an endpoint, a token or a topic, with the Web Push keys. The orchestrator **seals it in the store that [`secrets`](every-key-continued-2.md) names** and keeps only a keyed digest of it beside the device. The digest tells that an address is registered already. The notification store never sees an address. The section needs `secrets`. A process that serves routes (`all`, `control-plane`) builds the vault. A `worker` builds nothing for it.

The section needs the Cargo feature `push-webpush`, which is **on by default**. A build that drops it refuses the section when the file is read (exit 78) and never ignores it.

| Key | Type, default | When |
|---|---|---|
| `push.addressKey` | **secret**. The key the digest of a device's address is made with (HMAC-SHA-256), at least 32 bytes. It is not the key of another purpose: `threadTools.secret`, `sharing.secret` and `person.subjectKey` are refused here. **Changing it makes every registered device new**, so the people register their devices again | now |
| `push.webPush` | The Web Push channel (RFC 8030, 8291, 8292). It serves the browsers and the UnifiedPush distributors. The only channel today, and so required | now |
| `push.webPush.vapidPrivateKey` | **secret**. The VAPID private key: the 32 octets of a P-256 private scalar as base64url without padding, as `npx web-push generate-vapid-keys` prints it. The public half is derived from it and served to the web | now |
| `push.webPush.subject` | The contact of RFC 8292 section 2.1: a `mailto:` or an `https:` URI of at most 256 characters, none a control character or a double quote | now |
| `push.webPush.testOnly` | `false`. **For a development or test stack only.** Says that this process is one, so that `testOnlyEgressAllow` is read. **Refused when `server.environment` is `production`.** The process logs a warning at startup while it is set | now |
| `push.webPush.testOnlyEgressAllow` | none. **For a development or test stack only.** Exact lower-case host names (`mock-push`: no address, no `*.` entry, no port), at most 8, that the egress guard of [ADR 0046](../../architecture/09-architecture-decisions.md) lets a push endpoint name even when they resolve to a private address. **Refused unless `testOnly` is `true`**, and refused in production. Every other host is judged as before, at the registration of a device and at the connection | now |


The two test-only keys exist for [`dev/notify-e2e.sh`](../../../dev/notify-e2e.sh), whose push service is a container on the stack's own network. A deployment that serves people sets neither. [The push path](../notifications-v1/push-path.md) shows where the guard stands.

`push.addressKey` and `push.webPush.vapidPrivateKey` are two more of the secrets of the contract, which `the_secrets_are_the_twenty_nine_the_contract_names` in `crates/config/tests/schema.rs` lists. A secret that does not resolve stops the process at startup. So does one that is not a key. The error names the key and never its text. Changing the VAPID key makes every browser subscription refuse the next push, so the web subscribes again.

**The dispatcher that sends** (slice N3c) is built. It runs in a process that runs workers (`all`, `worker`), which builds the same vault and the Web Push sender from `push.webPush`. A process that serves routes (`all`, `control-plane`) builds it for the devices and the presence of the streams. A `worker` therefore needs the `push` section, `secrets` and its keys as well. A worker without `push` finishes a `notify` row as skipped and sends nothing. There is no new key.

Not built yet: the ntfy and APNs channels (`push.ntfy`, `push.apns`).

```yaml
secrets:
  store: pg
  pg:
    keys: [{ id: k1, key: { file: /run/secrets/user-secrets-key } }]
    current: k1
push:
  addressKey: { file: /run/secrets/push-address-key }
  webPush:
    vapidPrivateKey: { file: /run/secrets/push-vapid-key }
    subject: mailto:operator@example.com
```

#### The procedures

The devices are served as [CrateStack procedures](../chat-rpc.md), not as REST ([ADR 0133](../../architecture/09-architecture-decisions.md)). The REST paths below are the handlers behind them. Each needs `thread.read`. The full contract is [`notifications-v1.md`](../notifications-v1.md).

| Procedure | Handler | Does |
|---|---|---|
| `listMyDevices` | `GET /api/me/devices` | Lists the caller's devices, oldest first. Never an address |
| `registerDevice` | `POST /api/me/devices` | Takes the channel, the platform, a label and the subscription. Answers `{id}`. The same address again is the same device |
| `deleteDevice` | `DELETE /api/me/devices/{deviceId}` | Erases the sealed address, then the device. A device of another person is a 404 |
| `sendTestPush` | `POST /api/me/devices/{deviceId}/test` | Sends one push of kind `test` to the device, now and in one try. It has no thread and lives 60 seconds. At most five in a burst, then one every 12 seconds, per person and per process |
| `getNotificationSettings` | `GET /api/me/notification-settings` | `{level, language}`. `all` and `en` until the person changes them |
| `putNotificationSettings` | `PUT /api/me/notification-settings` | Replaces them. `level` is `all`, `needs_you` or `off`. `language` is `en`, and `en` when left out |
| `getNotification` | `GET /api/me/notifications/{notificationId}` | `{id, kind, thread, count, at}`: the caller's own notification, never a word of the thread. Another person's, one that never was and one that expired are the same 404 |
| `getThreadNotifications` | `GET /api/threads/{threadId}/notifications` | `{level}`. `inherit` until the person sets one. A thread that is not theirs is a 404 |
| `putThreadNotifications` | `PUT /api/threads/{threadId}/notifications` | Sets `all`, `needs_you`, `off` or `inherit`, and answers it |

The refusals have these codes: `notifications_disabled` (404), `too_many_devices` (409, the eleventh), `invalid_endpoint` and `channel_unavailable` (422), and `notifications_unavailable` (503). The settings add `invalid_level` and `invalid_language` (422). The test push adds `rate_limited` (429, with `Retry-After`), `no_sealed_address`, `device_gone` (the device is removed) and `push_refused` (409), `channel_unavailable` (422) and `push_unavailable` (503). An endpoint must be `https` and pass the egress guard of [ADR 0046](../../architecture/09-architecture-decisions.md), which refuses a private address.

`getConfig` gains `notifications: {channels, vapidPublicKey}` when the section is set. The web gives `vapidPublicKey` to `PushManager.subscribe` as the `applicationServerKey`.
