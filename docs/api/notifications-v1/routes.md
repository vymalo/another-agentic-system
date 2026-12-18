# Push notifications (v1): routes

Part of [Push notifications (v1)](../notifications-v1.md). Routes are served as [CrateStack procedures](../chat-rpc.md) ([ADR 0133](../../architecture/09-architecture-decisions.md)); the paths are the handlers behind them. `GET /api/config` is `getConfig`, whose answer gains `notifications: {channels, vapidPublicKey}` ([configuration](../config/people/push.md)).

Every route needs a signed-in person and `thread.read`. Another person's device is `404`. With no channel configured every route is `404 notifications_disabled`.

`channel` is `webpush`, `unifiedpush`, `ntfy` or `apns`; `platform` is `web`, `android`, `ios` or `desktop`.

| Route (procedure) | Body | Answer |
|---|---|---|
| `GET /api/me/devices` (`listMyDevices`) | | `{devices: [{id, channel, platform, label, createdAt, lastPushAt}]}`, never an address |
| `POST /api/me/devices` (`registerDevice`) | `{channel, platform, label, subscription?: {endpoint, keys}, token?}` | `201 {id}`; for `ntfy` also `{topic, server}` once. The same endpoint or token again is the same device |
| `DELETE /api/me/devices/{id}` (`deleteDevice`) | | `204` |
| `POST /api/me/devices/{id}/test` (`sendTestPush`) | | `202`: one `test` push now, one try, kept 60 s. Burst of 5, then one per 12 s: `429 rate_limited`. Also `409 no_sealed_address`, `device_gone`, `push_refused`; `422 channel_unavailable`; `503 push_unavailable` |

Settings and notifications are on [the settings page](settings.md).

How a device's address is kept: [addresses](addresses.md).
