# Push notifications: the web client

Part of [push notifications (v1)](../notifications-v1.md), [the client recipe](client-recipe.md).

- **The prompt.** A banner above the thread offers "Turn on notifications" while a thread waits for the person. It never shows on first load, and "Not now" is kept in the browser. The page `/notifications` has the same button, a test push and the person's level. The thread's own level is in the thread's menu.
- **The worker.** `push-sw.js` is a module worker at the site root. It shows one notification per push, with a fixed sentence for the `kind`, the `count` and no word of the thread. It treats the payload as untrusted: it drops a `kind` outside the table, a thread id that is not a plain id, and a count that is not a whole number. A push it cannot read still shows a generic one. It keys on `id`, tags with the thread and class, and opens `/threads/<id>` on a tap. It does not read `GET /api/me/notifications/{id}`, so a payload with only the `id` shows the generic notification.
- **The device.** The browser keeps the id `registerDevice` gave it and a digest of its endpoint, never the endpoint. The id is the `deviceId` that `connectThread` sends as `X-Vymalo-Device`. When the app opens and on `pushsubscriptionchange`, the page registers the new endpoint and deletes the old device, because `PATCH` is not built. A device the orchestrator no longer lists is registered again.
- **The stream.** The page closes the connect stream after 30 s hidden and follows again from its last event on return.
