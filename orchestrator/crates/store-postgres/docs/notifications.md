# Notifications (ADR 0077)

`PgStore` implements `NotificationStore` in `src/notifications.rs`. `tests/notifications.rs` runs the conformance suite and cannot skip.

| Migration | Adds |
|---|---|
| `0052_notifications` | `notification_devices`, `notification_settings`, `notification_thread_levels`, `notifications`. A write takes the owner's advisory lock (class `notf`), which keeps the limit of ten devices and once-only registration |
| `0059_notification_device_digest` | replaces the address columns with `address_digest`, a keyed digest. **The store never holds an address**; the application seals it in the secret store. It dropped old rows, of which none could exist |
| `0063_notification_presence` | outbox kind `notify` (`outbox_kind_check`) and `notification_presence`: a lease of a device on a thread, key `(device, thread)`, end `lapses_at` |
| `0082_notification_idle` | the kind `idle` in the CHECK of `notifications.kind` |

- The tables have no foreign key to `threads`: deleting a thread calls `erase_thread_notifications`.
- A presence renewal sweeps the person's lapsed leases and takes no owner lock. Removing a device, and erasing a thread or a person, delete its leases.
- `enqueue_outbox` inserts outbox rows for a thread with no event and no version bump, and leaves a row whose id is held.
