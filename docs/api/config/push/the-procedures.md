# The orchestrator's configuration file: push (5 of 7)

[All parts](../push.md)

#### The procedures

The devices are served as [CrateStack procedures](../../chat-rpc.md), not as REST ([ADR 0133](../../../architecture/09-architecture-decisions.md)). The REST paths below are the handlers behind them. Each needs `thread.read`. The full contract is [`notifications-v1.md`](../../notifications-v1.md).

| Procedure | Handler | Does |
|---|---|---|
| `listMyDevices` | `GET /api/me/devices` | Lists the caller's devices, oldest first. Never an address |
| `registerDevice` | `POST /api/me/devices` | Takes the channel, the platform, a label and the subscription. Answers `{id}`. The same address again is the same device |
| `deleteDevice` | `DELETE /api/me/devices/{deviceId}` | Erases the sealed address, then the device. A device of another person is a 404 |
| `sendTestPush` | `POST /api/me/devices/{deviceId}/test` | Sends one push of kind `test` to the device, now and in one try. It has no thread and lives 60 seconds. At most five in a burst, then one every 12 seconds, per person and per process |
| `getNotificationSettings` | `GET /api/me/notification-settings` | `{level, language}`. `all` and `en` until the person changes them |
| `putNotificationSettings` | `PUT /api/me/notification-settings` | Replaces them. `level` is `all`, `needs_you` or `off`. `language` is `en`, and `en` when left out |
