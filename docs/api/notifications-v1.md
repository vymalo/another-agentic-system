# Push notifications (v1)

**Status:** contract proposed 2026-11-19 by [ADR 0077](../architecture/09-architecture-decisions.md) (accepted). **Built:** the log's intents, ports and stores. The Web Push sender (`orch-push-webpush`) is built, with a person's devices, the dispatcher, the settings and test push, and the notifications of the log. The web client and the end-to-end path ([push path](notifications-v1/push-path.md)) are built. **Not built:** ntfy, APNs, rotating `push.addressKey`, `PATCH` of devices.

A push tells a device that a thread waits for the person or ended. It never carries what the thread says: the log is the truth, a push a hint to open the app.

## Constants

| Name | Value (proposed) | What |
|---|---|---|
| Devices per person | 10 | The eleventh `POST /api/me/devices` is `409 too_many_devices` |
| Payload | at most 4096 bytes, encrypted | What a push service must accept (RFC 8291 §4) |
| Presence lease | 45 s, renewed every 20 s | How long an open connect stream keeps a thread quiet on its device |
| `needs_you` expiry | what waits expires, or 24 h | A push is never sent after it |
| `done` expiry | 6 h | |
| Retries | from 15 s, doubling, at most 10 min, 8 attempts | `Retry-After` wins when longer |

More: [addresses](notifications-v1/addresses.md), [kinds](notifications-v1/kinds.md), [routes](notifications-v1/routes.md), [what a push carries](notifications-v1/payload.md), [where one comes from](notifications-v1/origin.md), [the dispatcher](notifications-v1/dispatcher.md), [the client recipe](notifications-v1/client-recipe.md).
