# Push notifications (ADR 0077)

Two ports.

- **`NotificationStore`** keeps a person's devices (at most `MAX_DEVICES` = 10), settings, a level per thread, and the notifications `orch_core::fold_notifications` makes. A supertrait of `ThreadStore`; new implementers must implement it. Another person's device or notification is `NotFound` or `None`. The store keeps one notification per `(thread, cause, kind)`; a newer one of the same thread and class supersedes the older.
- **`PushSender`** hands one `Push` to one channel. A `Push` holds ids and counts and no word of the thread. It answers `Ok`, `PushError::Gone` (drop the device), `Retry` (with the service's wait) or `Refused`.

**The address stays out of the store.** A `DeviceAddress` is wiped on drop and silent in `Debug`, and is not a field of `Device`. The application seals it in the `SecretStore` under `SecretServer::device(id)` (`to_material`). The store keeps an `AddressDigest`, a keyed digest of `(person, channel, address)`; the same channel and digest is the same device.

**Presence.** `renew_presence`, `clear_presence`, `is_present` keep a device's lease on a thread (`PRESENCE_LEASE` 45 s, `PRESENCE_RENEW` 20 s). So a stream and the dispatcher may sit on different replicas. A device not the owner's is `NotFound` and writes nothing.

`OutboxKind::Notify` and `OutboxPayload::Notify` (two ids) are the row of one push.

Doubles: `MemoryNotificationStore`, `MemoryPushSender`. Testkits: `notification_store_conformance!`, `push_sender_conformance!`.
