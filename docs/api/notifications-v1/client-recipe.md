# Push notifications (v1): the client recipe

This page is part of [Push notifications (v1)](../notifications-v1.md).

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
