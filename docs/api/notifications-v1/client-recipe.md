# Push notifications: the client recipe

Part of [push notifications (v1)](../notifications-v1.md).

1. Ask the OS or browser for permission only after the person meets a first wait, never on first open.
2. Register the device:
   - Web: register a service worker, read `vapidPublicKey` from `GET /api/config`, call `PushManager.subscribe` with `userVisibleOnly: true`, then `POST /api/me/devices`.
   - Android: register with the person's UnifiedPush distributor and post its endpoint and keys.
   - iOS: post the APNs device token at each launch.
3. On a push, build the title from `kind` in the UI language, use `thread` and `kind` as the notification tag, and open the thread on a tap. With the id alone, read `GET /api/me/notifications/{id}` first.
4. A push may arrive twice: key on `id`.
5. A changed setting or a removed device takes effect for the next push.

See [the web client](web-client.md).
