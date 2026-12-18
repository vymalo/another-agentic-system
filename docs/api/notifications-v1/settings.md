# Push notifications (v1): settings routes

Part of [Push notifications (v1)](../notifications-v1.md); the device routes are in [routes](routes.md). Every route needs a signed-in person and `thread.read`; another person's setting or notification is `404`.

| Route (procedure) | Body | Answer |
|---|---|---|
| `GET`, `PUT /api/me/notification-settings` | `{level: all, needs_you or off; language?: "en"}` | The level (`all` until changed; a new device starts at `all`) and the language of ntfy's text. `422 invalid_level`, `422 invalid_language` |
| `GET`, `PUT /api/threads/{id}/notifications` | `{level: all, needs_you, off or inherit}` | The thread's level, `inherit` until set. `422 invalid_level` |
| `GET /api/me/notifications/{id}` (`getNotification`) | | `{id, kind, thread, count, at}`, never a word of the thread. `404` for another person's, unknown and expired alike |
