# orch-app: telling a notification

- `App::tell` records a notification and writes one `notify` outbox row per device that may hear of it: the level of the thread or person must want the class, and a sender must exist for the channel. `notify_row_id` makes the row id from notification and device, so telling twice writes each row once. `App::tell_all` also withdraws what the person answered.
- The caller is `App::notify_after_commit` (`src/app/commit.rs`), run once the commit of a thread's log is stored. It reads nothing for a commit that wrote no wait, end, pull request or answer. Otherwise it reads the event kinds the fold uses, runs the pure `orch_core::fold_notifications`, and tells what it says of this commit's events. A failure is logged and never fails the commit.
- `App::notification` reads one back for its owner (`getNotification`).
- `App::keep_present` takes a device's lease on a thread (45 s, renewed every 20 s) and returns a `PresenceGuard`; dropping it ends the lease. A device that is not the caller's gives no guard.
- The dispatcher's `notify` path (`src/dispatcher/notify.rs`) reads the notification, device, levels, presence and sealed address, then sends one push of ids and a count.

Tests: `tests/notify.rs`, `tests/notify_from_log.rs`.
