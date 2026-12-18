# Push notifications (v1): the dispatcher

Part of [Push notifications (v1)](../notifications-v1.md). One `notify` outbox row is one push of one notification to one device. It holds two ids and is unordered.

A row is written for a device only in two cases together. The thread's level (its own, or the person's) wants the notification's class, and the deployment has a sender for the device's channel. The id is a function of the notification and the device, so one notification told twice writes each row once.

The dispatcher reads in this order and stops at the first that ends the row:

| It finds | Logged | The row |
|---|---|---|
| No sender in this process | `failed` | skipped |
| Thread, device or notification gone or expired | `expired` | skipped |
| Notification superseded, or the level now says no | `superseded` | skipped |
| The device has the thread open | `quiet` | skipped |
| No sealed address, or `404`/`410`: the device is dropped | `gone` | skipped |
| `201` | `delivered` | delivered |
| `408`, `429`, `5xx`, a failed connection, a secret store down | `retry` | pending again |
| Any other status, or the eighth try | `failed` | dead |

Retries follow the [constants](../notifications-v1.md#constants); none falls after the expiry. A push's `TTL` is what is left of the notification's life, at least one second.

Each attempt logs the device id, channel, class and outcome. Never an endpoint, key, token, topic or payload. The steps from commit to device, with each failing edge, are in [the push path](push-path.md).
