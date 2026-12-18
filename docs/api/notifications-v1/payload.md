# Push notifications (v1): what a push carries

Part of [Push notifications (v1)](../notifications-v1.md).

| Channel | The device receives |
|---|---|
| Web Push, UnifiedPush (encrypted, RFC 8291) | `{"v": 1, "id": "<notification id>", "kind": "needs_you", "thread": "<thread id>", "count": 2}` |
| APNs | `{"v": 1, "id": "<notification id>"}` with `mutable-content`; the app's service extension reads the rest from `GET /api/me/notifications/{id}` |
| ntfy | A fixed title for the `kind` in the person's language, the count and a link to the thread |

Never in a push: a message, a thread's title or description, a tool's input or output, a secret, an agent's name.

## The Web Push request

`webpush` and `unifiedpush` send one `POST` to the device's endpoint. The body is the payload above, encrypted with `aes128gcm` and padded to a multiple of 256 octets.

| Header | Value |
|---|---|
| `Content-Encoding` | `aes128gcm` |
| `TTL` | The push's lifetime in seconds |
| `Urgency` | `high` for `needs_you` and `idle`, else `normal` (RFC 8030) |
| `Topic` | 32 characters, a keyed hash of thread and class: the same pair collapses on the device |
| `Authorization` | `vapid t=<token>, k=<public key>`: an ES256 token for the endpoint's origin, valid 12 hours (RFC 8292) |

`201` is delivered. `404` or `410` drops the device. `408`, `429`, `5xx` or a failed connection is retried, after `Retry-After` when in seconds. Any other status is not. The sender runs the egress guard again at the connection and sends nothing to a private address.
