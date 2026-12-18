//! `NotificationStore` over Postgres: a person's devices, push settings and notifications (ADR 0077,
//! migrations `0052` and `0059`).
//!
//! The tables are `notification_devices`, `notification_settings`, `notification_thread_levels` and
//! `notifications`, **beside the log**: no event records one and there is no foreign key to
//! `threads`; the thread's deletion calls `erase_thread_notifications`.
//!
//! - **The owner predicate is in every statement.** A device or a notification of another person is
//!   `NotFound` or `None`, the same as one that never existed.
//! - **The store never holds an address** (migration `0059`, the owner's decision of 2026-12-12): the
//!   application seals it in the secret store and gives this store a keyed digest of it, which is all
//!   the once-only registration needs. A listing cannot carry an endpoint, a token, a topic or a key
//!   because the table has no column for one.
//! - **The limit of ten devices, the once-only registration and the collapse of notifications are
//!   kept under a lock of the owner**, taken first by every write that needs one:
//!   `pg_advisory_xact_lock(NOTIFY_OWNER_LOCK_CLASS, hashtext(owner))`. The class is `notf`, a key
//!   space of its own.
//! - **Every write is its own `READ COMMITTED` transaction** with [`LOCK_TIMEOUT`] (2 s).
//! - **Nothing of a device is logged** and no error holds an address, an owner or a label.

use std::time::Duration;

use jiff::Timestamp;
use orch_core::{ErrorClass, NotifyClass, NotifyIntent, NotifyKind, ThreadId, UserId};
use orch_ports::{
    AddressDigest, Channel, Device, DeviceId, DeviceLabel, DeviceUpdate, LanguageTag, MAX_DEVICES,
    NewDevice, Notification, NotificationId, NotificationSettings, NotificationStore,
    NotificationStoreError, NotifyLevel, Platform, Recorded, Registered, ThreadLevel,
    notify_kind_word, parse_notify_kind,
};
use uuid::Uuid;

use crate::codec::{to_db, ts};
use crate::error::{DbFailure, SqlError, is_unique_violation};
use crate::sql::{Tx, query, query_as, query_scalar};
use crate::store::PgStore;

/// How long a write waits for a lock, the owner's first and then the row's, before it gives up as
/// [`NotificationStoreError::Unavailable`]: two seconds (the reasoning of the prompts' store).
pub const LOCK_TIMEOUT: Duration = Duration::from_secs(2);

/// The `classid` of the owner's advisory lock: the first of the two `int4` arguments of
/// `pg_advisory_xact_lock(int4, int4)`, the second being `hashtext(owner)`. `0x6e6f_7466` is `notf`:
/// a class of its own, so a device never waits for a prompt's, a preset's or a note's.
pub const NOTIFY_OWNER_LOCK_CLASS: i32 = 0x6e6f_7466;

/// The constraint names of the migration.
const DEVICE_PRIMARY_KEY: &str = "notification_devices_pk";
const DEVICE_DIGEST: &str = "notification_devices_digest_per_owner";
const NOTIFICATION_PRIMARY_KEY: &str = "notifications_pk";

/// A device as a read returns it: never its address.
type DeviceRow = (Uuid, String, String, String, Timestamp, Option<Timestamp>);

const DEVICE_COLUMNS: &str = "id, channel, platform, label, created_at, last_push_at";

/// A notification as a read returns it.
type NotificationRow = (
    Uuid,
    String,
    Uuid,
    i64,
    i64,
    Timestamp,
    Option<Timestamp>,
    bool,
);

const NOTIFICATION_COLUMNS: &str = "id, kind, thread, count, cause, at, expires, superseded";

impl PgStore {
    /// Begins a write: `READ COMMITTED`, with the wait for a lock bounded by [`LOCK_TIMEOUT`].
    async fn begin_notification_write(&self) -> Result<Tx, NotificationStoreError> {
        let mut tx = self
            .pool()
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
            .await
            .map_err(db_err)?;
        let bounded = query(format!(
            "SET LOCAL lock_timeout = '{}ms'",
            LOCK_TIMEOUT.as_millis()
        ))
        .execute(&mut *tx)
        .await;
        if let Err(err) = bounded {
            let _ = tx.rollback().await;
            return Err(db_err(err));
        }
        Ok(tx)
    }

    /// Begins a write that holds the owner's lock until it ends.
    async fn begin_notification_write_locked(
        &self,
        owner: &UserId,
    ) -> Result<Tx, NotificationStoreError> {
        let mut tx = self.begin_notification_write().await?;
        let taken = query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
            .bind(NOTIFY_OWNER_LOCK_CLASS)
            .bind(owner.as_str())
            .execute(&mut *tx)
            .await;
        if let Err(err) = taken {
            let _ = tx.rollback().await;
            return Err(db_err(err));
        }
        Ok(tx)
    }
}

impl NotificationStore for PgStore {
    async fn register_device(
        &self,
        owner: &UserId,
        device: NewDevice,
        at: Timestamp,
    ) -> Result<Registered, NotificationStoreError> {
        let mut tx = self.begin_notification_write_locked(owner).await?;
        // The digest first: a device that holds it is updated, whatever the count.
        let held: Option<Uuid> = query_scalar(
            "SELECT id FROM notification_devices \
             WHERE owner = $1 AND channel = $2 AND address_digest = $3",
        )
        .bind(owner.as_str())
        .bind(device.channel.as_str())
        .bind(device.digest.as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        if let Some(id) = held {
            let row: DeviceRow = query_as(format!(
                "UPDATE notification_devices SET platform = $3, label = $4 \
                 WHERE id = $1 AND owner = $2 RETURNING {DEVICE_COLUMNS}"
            ))
            .bind(id)
            .bind(owner.as_str())
            .bind(device.platform.as_str())
            .bind(device.label.as_str())
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
            tx.commit().await.map_err(db_err)?;
            return Ok(Registered {
                device: device_of(row)?,
                created: false,
            });
        }
        let taken: bool =
            query_scalar("SELECT EXISTS (SELECT 1 FROM notification_devices WHERE id = $1)")
                .bind(device.id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?;
        if taken {
            abandon(tx).await;
            return Err(NotificationStoreError::Taken);
        }
        // The count is taken with the owner's lock held: no other registration of this owner is
        // between this count and this insert.
        let count: i64 = query_scalar("SELECT count(*) FROM notification_devices WHERE owner = $1")
            .bind(owner.as_str())
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
        if !usize::try_from(count).is_ok_and(|count| count < MAX_DEVICES) {
            abandon(tx).await;
            return Err(NotificationStoreError::TooManyDevices { limit: MAX_DEVICES });
        }
        let inserted: Result<DeviceRow, SqlError> = query_as(format!(
            "INSERT INTO notification_devices \
               (id, owner, channel, platform, label, address_digest, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {DEVICE_COLUMNS}"
        ))
        .bind(device.id.0)
        .bind(owner.as_str())
        .bind(device.channel.as_str())
        .bind(device.platform.as_str())
        .bind(device.label.as_str())
        .bind(device.digest.as_str())
        .bind(to_db(at))
        .fetch_one(&mut *tx)
        .await;
        let row = match inserted {
            Ok(row) => row,
            Err(err)
                if is_unique_violation(&err, Some(DEVICE_PRIMARY_KEY))
                    || is_unique_violation(&err, Some(DEVICE_DIGEST)) =>
            {
                abandon(tx).await;
                return Err(NotificationStoreError::Taken);
            }
            Err(err) => return Err(db_err(err)),
        };
        tx.commit().await.map_err(db_err)?;
        Ok(Registered {
            device: device_of(row)?,
            created: true,
        })
    }

    async fn list_devices(&self, owner: &UserId) -> Result<Vec<Device>, NotificationStoreError> {
        let rows: Vec<DeviceRow> = query_as(format!(
            "SELECT {DEVICE_COLUMNS} FROM notification_devices WHERE owner = $1 \
             ORDER BY created_at, id"
        ))
        .bind(owner.as_str())
        .fetch_all(self.pool())
        .await
        .map_err(db_err)?;
        rows.into_iter().map(device_of).collect()
    }

    async fn update_device(
        &self,
        owner: &UserId,
        id: DeviceId,
        update: DeviceUpdate,
    ) -> Result<Device, NotificationStoreError> {
        let mut tx = self.begin_notification_write_locked(owner).await?;
        let channel: Option<String> = query_scalar(
            "SELECT channel FROM notification_devices WHERE id = $1 AND owner = $2 FOR UPDATE",
        )
        .bind(id.0)
        .bind(owner.as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        let Some(channel) = channel else {
            abandon(tx).await;
            return Err(NotificationStoreError::NotFound);
        };
        let label = update.label.as_ref().map(DeviceLabel::as_str);
        let new_digest = update.digest.as_ref().map(AddressDigest::as_str);
        let updated: Result<DeviceRow, SqlError> = query_as(format!(
            "UPDATE notification_devices SET label = COALESCE($3, label), \
               address_digest = COALESCE($4, address_digest) \
             WHERE id = $1 AND owner = $2 RETURNING {DEVICE_COLUMNS}"
        ))
        .bind(id.0)
        .bind(owner.as_str())
        .bind(label)
        .bind(new_digest)
        .fetch_one(&mut *tx)
        .await;
        let row = match updated {
            Ok(row) => row,
            Err(err) if is_unique_violation(&err, Some(DEVICE_DIGEST)) => {
                abandon(tx).await;
                return Err(NotificationStoreError::Taken);
            }
            Err(err) => return Err(db_err(err)),
        };
        debug_assert_eq!(row.1, channel, "the channel does not change");
        tx.commit().await.map_err(db_err)?;
        device_of(row)
    }

    async fn remove_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<(), NotificationStoreError> {
        // The leases of the device go in the same statement. A renewal that raced it can leave one
        // behind for at most the length of a lease, and the next renewal of the person sweeps it.
        let gone: Option<Uuid> = query_scalar(
            "WITH gone AS ( \
               DELETE FROM notification_devices WHERE id = $1 AND owner = $2 RETURNING id), \
             leases AS ( \
               DELETE FROM notification_presence \
               WHERE device = $1 AND owner = $2 AND EXISTS (SELECT 1 FROM gone)) \
             SELECT id FROM gone",
        )
        .bind(id.0)
        .bind(owner.as_str())
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        gone.map(|_| ()).ok_or(NotificationStoreError::NotFound)
    }

    async fn get_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<Device, NotificationStoreError> {
        let row: Option<DeviceRow> = query_as(format!(
            "SELECT {DEVICE_COLUMNS} FROM notification_devices WHERE id = $1 AND owner = $2"
        ))
        .bind(id.0)
        .bind(owner.as_str())
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        device_of(row.ok_or(NotificationStoreError::NotFound)?)
    }

    async fn mark_device_pushed(
        &self,
        owner: &UserId,
        id: DeviceId,
        at: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        let marked: Option<Uuid> = query_scalar(
            "UPDATE notification_devices SET last_push_at = $3 \
             WHERE id = $1 AND owner = $2 RETURNING id",
        )
        .bind(id.0)
        .bind(owner.as_str())
        .bind(to_db(at))
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        marked.map(|_| ()).ok_or(NotificationStoreError::NotFound)
    }

    async fn get_notification_settings(
        &self,
        owner: &UserId,
    ) -> Result<NotificationSettings, NotificationStoreError> {
        let row: Option<(String, String)> =
            query_as("SELECT level, language FROM notification_settings WHERE owner = $1")
                .bind(owner.as_str())
                .fetch_optional(self.pool())
                .await
                .map_err(db_err)?;
        let Some((level, language)) = row else {
            return Ok(NotificationSettings::default());
        };
        Ok(NotificationSettings {
            level: NotifyLevel::parse(&level).ok_or_else(corrupt_row)?,
            language: LanguageTag::new(&language).map_err(corrupt)?,
        })
    }

    async fn put_notification_settings(
        &self,
        owner: &UserId,
        settings: NotificationSettings,
    ) -> Result<(), NotificationStoreError> {
        query(
            "INSERT INTO notification_settings (owner, level, language) VALUES ($1, $2, $3) \
             ON CONFLICT (owner) DO UPDATE SET level = excluded.level, language = excluded.language",
        )
        .bind(owner.as_str())
        .bind(settings.level.as_str())
        .bind(settings.language.as_str())
        .execute(self.pool())
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn get_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<ThreadLevel, NotificationStoreError> {
        let level: Option<String> = query_scalar(
            "SELECT level FROM notification_thread_levels WHERE owner = $1 AND thread = $2",
        )
        .bind(owner.as_str())
        .bind(thread.0)
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        match level {
            None => Ok(ThreadLevel::Inherit),
            Some(level) => Ok(ThreadLevel::Set(
                NotifyLevel::parse(&level).ok_or_else(corrupt_row)?,
            )),
        }
    }

    async fn put_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
        level: ThreadLevel,
    ) -> Result<(), NotificationStoreError> {
        match level {
            ThreadLevel::Inherit => {
                query("DELETE FROM notification_thread_levels WHERE owner = $1 AND thread = $2")
                    .bind(owner.as_str())
                    .bind(thread.0)
                    .execute(self.pool())
                    .await
                    .map_err(db_err)?;
            }
            ThreadLevel::Set(level) => {
                query(
                    "INSERT INTO notification_thread_levels (owner, thread, level) \
                     VALUES ($1, $2, $3) \
                     ON CONFLICT (owner, thread) DO UPDATE SET level = excluded.level",
                )
                .bind(owner.as_str())
                .bind(thread.0)
                .bind(level.as_str())
                .execute(self.pool())
                .await
                .map_err(db_err)?;
            }
        }
        Ok(())
    }

    async fn record_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        intent: &NotifyIntent,
        at: Timestamp,
    ) -> Result<Recorded, NotificationStoreError> {
        let mut tx = self.begin_notification_write_locked(owner).await?;
        // The twin first: the same intent again is the first notification, whatever the id.
        let twin: Option<NotificationRow> = query_as(format!(
            "SELECT {NOTIFICATION_COLUMNS} FROM notifications \
             WHERE owner = $1 AND thread = $2 AND cause = $3 AND kind = $4"
        ))
        .bind(owner.as_str())
        .bind(intent.thread.0)
        .bind(intent.cause)
        .bind(notify_kind_word(intent.kind))
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        if let Some(twin) = twin {
            abandon(tx).await;
            return Ok(Recorded {
                notification: notification_of(twin)?,
                fresh: false,
            });
        }
        let inserted: Result<NotificationRow, SqlError> = query_as(format!(
            "INSERT INTO notifications \
               (id, owner, thread, kind, count, cause, at, expires, superseded) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, false) RETURNING {NOTIFICATION_COLUMNS}"
        ))
        .bind(id.0)
        .bind(owner.as_str())
        .bind(intent.thread.0)
        .bind(notify_kind_word(intent.kind))
        .bind(i64::from(intent.count))
        .bind(intent.cause)
        .bind(to_db(at))
        .bind(intent.expires.map(to_db))
        .fetch_one(&mut *tx)
        .await;
        let row = match inserted {
            Ok(row) => row,
            Err(err) if is_unique_violation(&err, Some(NOTIFICATION_PRIMARY_KEY)) => {
                abandon(tx).await;
                return Err(NotificationStoreError::Taken);
            }
            Err(err) => return Err(db_err(err)),
        };
        // A newer notification of the same (thread, class) supersedes the older ones.
        query(
            "UPDATE notifications SET superseded = true \
             WHERE owner = $1 AND thread = $2 AND id <> $3 AND kind = ANY($4) AND NOT superseded",
        )
        .bind(owner.as_str())
        .bind(intent.thread.0)
        .bind(id.0)
        .bind(class_words(intent.class))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(Recorded {
            notification: notification_of(row)?,
            fresh: true,
        })
    }

    async fn withdraw_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
        class: NotifyClass,
    ) -> Result<u32, NotificationStoreError> {
        let mut tx = self.begin_notification_write_locked(owner).await?;
        let changed: Vec<Uuid> = query_scalar(
            "UPDATE notifications SET superseded = true \
             WHERE owner = $1 AND thread = $2 AND kind = ANY($3) AND NOT superseded RETURNING id",
        )
        .bind(owner.as_str())
        .bind(thread.0)
        .bind(class_words(class))
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        u32::try_from(changed.len())
            .map_err(|_| NotificationStoreError::internal("too many notifications changed"))
    }

    async fn get_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        now: Timestamp,
    ) -> Result<Option<Notification>, NotificationStoreError> {
        let row: Option<NotificationRow> = query_as(format!(
            "SELECT {NOTIFICATION_COLUMNS} FROM notifications \
             WHERE id = $1 AND owner = $2 AND (expires IS NULL OR expires > $3)"
        ))
        .bind(id.0)
        .bind(owner.as_str())
        .bind(to_db(now))
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        row.map(notification_of).transpose()
    }

    async fn renew_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        until: Timestamp,
        now: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        // No owner lock: a lease is a hint, written every twenty seconds by every open stream, and
        // nothing here counts or collapses. The sweep spares the pair it is about to write.
        query(
            "DELETE FROM notification_presence \
             WHERE owner = $1 AND lapses_at <= $2 AND NOT (device = $3 AND thread = $4)",
        )
        .bind(owner.as_str())
        .bind(to_db(now))
        .bind(device.0)
        .bind(thread.0)
        .execute(self.pool())
        .await
        .map_err(db_err)?;
        let written = query(
            "INSERT INTO notification_presence (owner, device, thread, lapses_at) \
             SELECT $1::text, d.id, $3::uuid, $4::timestamptz FROM notification_devices d WHERE d.id = $2 AND d.owner = $1 \
             ON CONFLICT (device, thread) DO UPDATE SET lapses_at = EXCLUDED.lapses_at",
        )
        .bind(owner.as_str())
        .bind(device.0)
        .bind(thread.0)
        .bind(to_db(until))
        .execute(self.pool())
        .await
        .map_err(db_err)?;
        if written.rows_affected() == 0 {
            return Err(NotificationStoreError::NotFound);
        }
        Ok(())
    }

    async fn clear_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        query("DELETE FROM notification_presence WHERE owner = $1 AND device = $2 AND thread = $3")
            .bind(owner.as_str())
            .bind(device.0)
            .bind(thread.0)
            .execute(self.pool())
            .await
            .map(|_| ())
            .map_err(db_err)
    }

    async fn is_present(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        now: Timestamp,
    ) -> Result<bool, NotificationStoreError> {
        query_scalar(
            "SELECT EXISTS (SELECT 1 FROM notification_presence \
             WHERE owner = $1 AND device = $2 AND thread = $3 AND lapses_at > $4)",
        )
        .bind(owner.as_str())
        .bind(device.0)
        .bind(thread.0)
        .bind(to_db(now))
        .fetch_one(self.pool())
        .await
        .map_err(db_err)
    }

    async fn erase_thread_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        let mut tx = self.begin_notification_write_locked(owner).await?;
        for statement in [
            "DELETE FROM notifications WHERE owner = $1 AND thread = $2",
            "DELETE FROM notification_thread_levels WHERE owner = $1 AND thread = $2",
            "DELETE FROM notification_presence WHERE owner = $1 AND thread = $2",
        ] {
            query(statement)
                .bind(owner.as_str())
                .bind(thread.0)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)
    }

    async fn erase_owner_notifications(
        &self,
        owner: &UserId,
    ) -> Result<(), NotificationStoreError> {
        let mut tx = self.begin_notification_write_locked(owner).await?;
        for statement in [
            "DELETE FROM notifications WHERE owner = $1",
            "DELETE FROM notification_thread_levels WHERE owner = $1",
            "DELETE FROM notification_settings WHERE owner = $1",
            "DELETE FROM notification_presence WHERE owner = $1",
            "DELETE FROM notification_devices WHERE owner = $1",
        ] {
            query(statement)
                .bind(owner.as_str())
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)
    }
}

/// The kinds a class collapses, as the column keeps them.
fn class_words(class: NotifyClass) -> Vec<&'static str> {
    [
        NotifyKind::NeedsYou,
        NotifyKind::Done,
        NotifyKind::Failed,
        NotifyKind::PullRequest,
        NotifyKind::Idle,
    ]
    .into_iter()
    .filter(|kind| kind.class() == class)
    .map(notify_kind_word)
    .collect()
}

/// Ends a transaction that wrote nothing, which releases the locks it holds at once.
async fn abandon(tx: Tx) {
    // a failed rollback is a connection that is gone, and the server has released the locks then
    let _ = tx.rollback().await;
}

/// A row, read back through the rules of the port: whatever is wrong is `Internal`, with a sentence
/// that holds no owner, no label and no word of an address.
fn device_of(row: DeviceRow) -> Result<Device, NotificationStoreError> {
    let (id, channel, platform, label, created_at, last_push_at) = row;
    Ok(Device {
        id: DeviceId(id),
        channel: Channel::parse(&channel).ok_or_else(corrupt_row)?,
        platform: Platform::parse(&platform).ok_or_else(corrupt_row)?,
        label: DeviceLabel::new(&label).map_err(corrupt)?,
        created_at,
        last_push_at,
    })
}

fn notification_of(row: NotificationRow) -> Result<Notification, NotificationStoreError> {
    let (id, kind, thread, count, cause, at, expires, superseded) = row;
    Ok(Notification {
        id: NotificationId(id),
        kind: parse_notify_kind(&kind).ok_or_else(corrupt_row)?,
        thread: ThreadId(thread),
        count: u32::try_from(count).map_err(|_| corrupt_row())?,
        cause,
        at: ts(at),
        expires: expires.map(ts),
        superseded,
    })
}

fn corrupt_row() -> NotificationStoreError {
    NotificationStoreError::internal("a row of the notification store does not decode")
}

fn corrupt(_: orch_ports::BadValue) -> NotificationStoreError {
    corrupt_row()
}

/// SQLSTATE `55P03`, `lock_not_available`: what a statement fails with when `lock_timeout` ends its
/// wait for a lock.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// A driver error as the port says it: a lock that was waited for too long, the network, the pool
/// and the SQLSTATEs that say "try again later" are `Unavailable`; **everything else is
/// `Internal`**, because a retry repeats it.
fn db_err(err: SqlError) -> NotificationStoreError {
    failure_err(DbFailure::of(&err))
}

/// [`db_err`] of the failure as this crate keeps it: its SQLSTATE and class decide, and it is the
/// source (it holds no parameter of the statement, and never a server's `DETAIL`).
fn failure_err(failure: DbFailure) -> NotificationStoreError {
    if failure.code() == Some(LOCK_NOT_AVAILABLE) {
        return NotificationStoreError::unavailable(
            "a person's notifications are locked by another writer for longer than a write waits; try again",
        )
        .with_source(failure);
    }
    match failure.class() {
        ErrorClass::Transient => {
            NotificationStoreError::unavailable("the database cannot be reached")
                .with_source(failure)
        }
        _ => NotificationStoreError::internal("the database refused the request")
            .with_source(failure),
    }
}
