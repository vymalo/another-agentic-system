# push: the procedures

The devices are served as [CrateStack procedures](../../chat-rpc.md), not REST ([ADR 0133](../../../architecture/09-architecture-decisions.md)); the REST paths are the handlers behind them. Each needs `thread.read`. The full contract is [notifications](../../notifications-v1.md).

| Procedure | Handler | Does |
|---|---|---|
| `listMyDevices` | `GET /api/me/devices` | the caller's devices, oldest first; never an address |
| `registerDevice` | `POST /api/me/devices` | takes channel, platform, label and subscription; answers `{id}`; the same address again is the same device |
| `deleteDevice` | `DELETE /api/me/devices/{deviceId}` | erases the sealed address, then the device; another person's is 404 |
| `sendTestPush` | `POST /api/me/devices/{deviceId}/test` | one push of kind `test`, now, one try, no thread, 60 s life; at most five in a burst, then one every 12 seconds, per person and process |
| `getNotificationSettings` | `GET /api/me/notification-settings` | `{level, language}`; `all` and `en` until changed |
| `putNotificationSettings` | `PUT /api/me/notification-settings` | replaces them; `level` is `all`, `needs_you` or `off`; `language` is `en` (also when left out) |
