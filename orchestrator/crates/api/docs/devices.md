# A person's devices (ADR 0077)

`src/devices.rs`, `tests/devices.rs`. Procedures (ADR 0133): `listMyDevices`, `registerDevice`, `deleteDevice`, `sendTestPush`, `getNotificationSettings`, `putNotificationSettings`, `getNotification` (the caller's own; 404 for another's or after expiry), `getThreadNotifications`, `putThreadNotifications`.

- `sendTestPush` is limited by `TEST_PUSH_LIMITS`: five, then one every 12 s, then 429 `rate_limited`.
- A registration holds an endpoint and two keys. An unknown member is refused unnamed. No answer holds an address.
- `AppError::Device`:
  - 404 `notifications_disabled`
  - 409 `too_many_devices`, `no_sealed_address`, `device_gone`, `push_refused`
  - 422 `invalid_endpoint`, `channel_unavailable`, `invalid_level`, `invalid_language`
  - 503 `notifications_unavailable`, `push_unavailable`, with `Retry-After`
- `getConfig` adds `notifications: {channels, vapidPublicKey}` when the deployment sends push.
