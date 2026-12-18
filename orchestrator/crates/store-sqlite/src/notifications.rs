//! `NotificationStore` over SQLite: a person's devices, push settings and notifications (ADR 0077,
//! migrations `0015` and `0022`).
//!
//! The tables are `notification_devices`, `notification_settings`, `notification_thread_levels` and
//! `notifications`, **beside the log**: no event records one and there is no foreign key to
//! `threads`; the thread's deletion calls `erase_thread_notifications`.
//!
//! - **One writer, one transaction.** Postgres needs an advisory lock of the owner so that the limit
//!   of ten devices holds under racing registrations; here every write is a `BEGIN IMMEDIATE`
//!   transaction on the one connection, so the count and the insert have nobody between them.
//! - **The owner predicate is in every statement.** A device or a notification of another person is
//!   `NotFound` or `None`, the same as one that never existed.
//! - **The store never holds an address** (migration `0022`, the owner's decision of 2026-12-12): the
//!   application seals it in the secret store and gives this store a keyed digest of it, which is all
//!   the once-only registration needs. The table has no column for an endpoint, a token, a topic or a
//!   key, so a listing cannot carry one.
//! - **Nothing of a device is logged** and no error holds an address, an owner or a label.

use jiff::Timestamp;
use orch_core::{NotifyClass, NotifyIntent, NotifyKind, ThreadId, UserId};
use orch_ports::{
    Channel, Device, DeviceId, DeviceLabel, DeviceUpdate, LanguageTag, MAX_DEVICES, NewDevice,
    Notification, NotificationId, NotificationSettings, NotificationStore, NotificationStoreError,
    NotifyLevel, Platform, Recorded, Registered, StoreError, ThreadLevel, notify_kind_word,
    parse_notify_kind,
};
use rusqlite::{OptionalExtension, Transaction, params};
use uuid::Uuid;

use crate::SqliteStore;
use crate::codec::{from_db, to_db, ts};
use crate::error::{store_err, unique_on};
use crate::store::write;

/// What a closure answers: the store's own failure outside, the port's refusal inside.
type Out<T> = Result<Result<T, NotificationStoreError>, StoreError>;

/// A device as a read returns it: never its address.
type DeviceRow = (String, String, String, String, i64, Option<i64>);

const DEVICE_COLUMNS: &str = "id, channel, platform, label, created_at, last_push_at";

/// A notification as a read returns it.
type NotificationRow = (String, String, String, i64, i64, i64, Option<i64>, bool);

const NOTIFICATION_COLUMNS: &str = "id, kind, thread, count, cause, at, expires, superseded";

fn device_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    ))
}

fn notification_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<NotificationRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        r.get(7)?,
    ))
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

fn exists(
    tx: &Transaction<'_>,
    sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<bool, StoreError> {
    tx.query_row(sql, args, |r| r.get::<_, bool>(0))
        .map_err(store_err)
}

/// The owner's device `id`, as a read returns it.
fn read_device(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
) -> Result<Option<DeviceRow>, StoreError> {
    tx.query_row(
        &format!("SELECT {DEVICE_COLUMNS} FROM notification_devices WHERE id = ?1 AND owner = ?2"),
        params![id, owner],
        device_row,
    )
    .optional()
    .map_err(store_err)
}

impl NotificationStore for SqliteStore {
    async fn register_device(
        &self,
        owner: &UserId,
        device: NewDevice,
        at: Timestamp,
    ) -> Result<Registered, NotificationStoreError> {
        let owner = owner.as_str().to_owned();
        let created_at = to_db(at).map_err(port_err)?;
        let id = device.id.0.to_string();
        let channel = device.channel.as_str();
        let platform = device.platform.as_str();
        let label = device.label.as_str().to_owned();
        let digest = device.digest.as_str().to_owned();
        let row = self
            .call(move |conn| {
                write(conn, |tx| -> Out<(DeviceRow, bool)> {
                    // The digest first: a device that holds it is updated, whatever the count.
                    let held: Option<String> = tx
                        .query_row(
                            "SELECT id FROM notification_devices \
                             WHERE owner = ?1 AND channel = ?2 AND address_digest = ?3",
                            params![owner, channel, digest],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(store_err)?;
                    if let Some(held) = held {
                        tx.execute(
                            "UPDATE notification_devices \
                             SET platform = ?3, label = ?4 \
                             WHERE id = ?1 AND owner = ?2",
                            params![held, owner, platform, label],
                        )
                        .map_err(store_err)?;
                        let row = read_device(tx, &owner, &held)?
                            .ok_or_else(|| StoreError::internal("a device vanished"))?;
                        return Ok(Ok((row, false)));
                    }
                    if exists(
                        tx,
                        "SELECT EXISTS (SELECT 1 FROM notification_devices WHERE id = ?1)",
                        &[&id],
                    )? {
                        return Ok(Err(NotificationStoreError::Taken));
                    }
                    let count: i64 = tx
                        .query_row(
                            "SELECT count(*) FROM notification_devices WHERE owner = ?1",
                            [&owner],
                            |r| r.get(0),
                        )
                        .map_err(store_err)?;
                    if !usize::try_from(count).is_ok_and(|count| count < MAX_DEVICES) {
                        return Ok(Err(NotificationStoreError::TooManyDevices {
                            limit: MAX_DEVICES,
                        }));
                    }
                    let inserted = tx.execute(
                        "INSERT INTO notification_devices \
                           (id, owner, channel, platform, label, address_digest, created_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![id, owner, channel, platform, label, digest, created_at],
                    );
                    match inserted {
                        Ok(_) => {}
                        Err(e)
                            if unique_on(&e, "notification_devices.id")
                                || unique_on(&e, "notification_devices.owner") =>
                        {
                            return Ok(Err(NotificationStoreError::Taken));
                        }
                        Err(e) => return Err(store_err(e)),
                    }
                    let row = read_device(tx, &owner, &id)?
                        .ok_or_else(|| StoreError::internal("a device vanished"))?;
                    Ok(Ok((row, true)))
                })
            })
            .await
            .map_err(port_err)??;
        Ok(Registered {
            device: device_of(row.0)?,
            created: row.1,
        })
    }

    async fn list_devices(&self, owner: &UserId) -> Result<Vec<Device>, NotificationStoreError> {
        let owner = owner.as_str().to_owned();
        let rows: Vec<DeviceRow> = self
            .call(move |conn| {
                let mut statement = conn
                    .prepare(&format!(
                        "SELECT {DEVICE_COLUMNS} FROM notification_devices WHERE owner = ?1 \
                         ORDER BY created_at, id"
                    ))
                    .map_err(store_err)?;
                statement
                    .query_map([&owner], device_row)
                    .map_err(store_err)?
                    .collect::<Result<_, _>>()
                    .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
        rows.into_iter().map(device_of).collect()
    }

    async fn update_device(
        &self,
        owner: &UserId,
        id: DeviceId,
        update: DeviceUpdate,
    ) -> Result<Device, NotificationStoreError> {
        let owner = owner.as_str().to_owned();
        let id = id.0.to_string();
        let label = update.label.as_ref().map(|l| l.as_str().to_owned());
        let digest = update.digest.as_ref().map(|d| d.as_str().to_owned());
        let row = self
            .call(move |conn| {
                write(conn, |tx| -> Out<DeviceRow> {
                    if read_device(tx, &owner, &id)?.is_none() {
                        return Ok(Err(NotificationStoreError::NotFound));
                    }
                    if let Some(label) = &label {
                        tx.execute(
                            "UPDATE notification_devices SET label = ?3 WHERE id = ?1 AND owner = ?2",
                            params![id, owner, label],
                        )
                        .map_err(store_err)?;
                    }
                    if let Some(digest) = &digest {
                        let updated = tx.execute(
                            "UPDATE notification_devices SET address_digest = ?3 \
                             WHERE id = ?1 AND owner = ?2",
                            params![id, owner, digest],
                        );
                        match updated {
                            Ok(_) => {}
                            Err(e) if unique_on(&e, "notification_devices.owner") => {
                                return Ok(Err(NotificationStoreError::Taken));
                            }
                            Err(e) => return Err(store_err(e)),
                        }
                    }
                    let row = read_device(tx, &owner, &id)?
                        .ok_or_else(|| StoreError::internal("a device vanished"))?;
                    Ok(Ok(row))
                })
            })
            .await
            .map_err(port_err)??;
        device_of(row)
    }

    async fn remove_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<(), NotificationStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.0.to_string());
        let gone = self
            .call(move |conn| {
                write(conn, |tx| {
                    let gone = tx
                        .execute(
                            "DELETE FROM notification_devices WHERE id = ?1 AND owner = ?2",
                            params![id, owner],
                        )
                        .map_err(store_err)?;
                    if gone > 0 {
                        tx.execute(
                            "DELETE FROM notification_presence WHERE device = ?1 AND owner = ?2",
                            params![id, owner],
                        )
                        .map_err(store_err)?;
                    }
                    Ok(gone)
                })
            })
            .await
            .map_err(port_err)?;
        if gone == 0 {
            return Err(NotificationStoreError::NotFound);
        }
        Ok(())
    }

    async fn get_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<Device, NotificationStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.0.to_string());
        let found: Option<DeviceRow> = self
            .call(move |conn| {
                conn.query_row(
                    &format!(
                        "SELECT {DEVICE_COLUMNS} FROM notification_devices \
                         WHERE id = ?1 AND owner = ?2"
                    ),
                    params![id, owner],
                    device_row,
                )
                .optional()
                .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
        device_of(found.ok_or(NotificationStoreError::NotFound)?)
    }

    async fn mark_device_pushed(
        &self,
        owner: &UserId,
        id: DeviceId,
        at: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.0.to_string());
        let at = to_db(at).map_err(port_err)?;
        let marked = self
            .call(move |conn| {
                conn.execute(
                    "UPDATE notification_devices SET last_push_at = ?3 WHERE id = ?1 AND owner = ?2",
                    params![id, owner, at],
                )
                .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
        if marked == 0 {
            return Err(NotificationStoreError::NotFound);
        }
        Ok(())
    }

    async fn get_notification_settings(
        &self,
        owner: &UserId,
    ) -> Result<NotificationSettings, NotificationStoreError> {
        let owner = owner.as_str().to_owned();
        let row: Option<(String, String)> = self
            .call(move |conn| {
                conn.query_row(
                    "SELECT level, language FROM notification_settings WHERE owner = ?1",
                    [&owner],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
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
        let owner = owner.as_str().to_owned();
        let (level, language) = (
            settings.level.as_str(),
            settings.language.as_str().to_owned(),
        );
        self.call(move |conn| {
            conn.execute(
                "INSERT INTO notification_settings (owner, level, language) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (owner) DO UPDATE SET level = excluded.level, \
                   language = excluded.language",
                params![owner, level, language],
            )
            .map(|_| ())
            .map_err(store_err)
        })
        .await
        .map_err(port_err)
    }

    async fn get_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<ThreadLevel, NotificationStoreError> {
        let (owner, thread) = (owner.as_str().to_owned(), thread.0.to_string());
        let level: Option<String> = self
            .call(move |conn| {
                conn.query_row(
                    "SELECT level FROM notification_thread_levels WHERE owner = ?1 AND thread = ?2",
                    params![owner, thread],
                    |r| r.get(0),
                )
                .optional()
                .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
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
        let (owner, thread) = (owner.as_str().to_owned(), thread.0.to_string());
        self.call(move |conn| match level {
            ThreadLevel::Inherit => conn
                .execute(
                    "DELETE FROM notification_thread_levels WHERE owner = ?1 AND thread = ?2",
                    params![owner, thread],
                )
                .map(|_| ())
                .map_err(store_err),
            ThreadLevel::Set(level) => conn
                .execute(
                    "INSERT INTO notification_thread_levels (owner, thread, level) \
                     VALUES (?1, ?2, ?3) \
                     ON CONFLICT (owner, thread) DO UPDATE SET level = excluded.level",
                    params![owner, thread, level.as_str()],
                )
                .map(|_| ())
                .map_err(store_err),
        })
        .await
        .map_err(port_err)
    }

    async fn record_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        intent: &NotifyIntent,
        at: Timestamp,
    ) -> Result<Recorded, NotificationStoreError> {
        let owner = owner.as_str().to_owned();
        let id = id.0.to_string();
        let thread = intent.thread.0.to_string();
        let kind = notify_kind_word(intent.kind);
        let classes = class_words(intent.class);
        let (count, cause) = (i64::from(intent.count), intent.cause);
        let at = to_db(at).map_err(port_err)?;
        let expires = intent.expires.map(to_db).transpose().map_err(port_err)?;
        let (row, fresh) = self
            .call(move |conn| {
                write(conn, |tx| -> Out<(NotificationRow, bool)> {
                    let select = format!(
                        "SELECT {NOTIFICATION_COLUMNS} FROM notifications \
                         WHERE owner = ?1 AND thread = ?2 AND cause = ?3 AND kind = ?4"
                    );
                    // The twin first: the same intent again is the first notification.
                    let twin = tx
                        .query_row(
                            &select,
                            params![owner, thread, cause, kind],
                            notification_row,
                        )
                        .optional()
                        .map_err(store_err)?;
                    if let Some(twin) = twin {
                        return Ok(Ok((twin, false)));
                    }
                    let inserted = tx.execute(
                        "INSERT INTO notifications \
                           (id, owner, thread, kind, count, cause, at, expires, superseded) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)",
                        params![id, owner, thread, kind, count, cause, at, expires],
                    );
                    match inserted {
                        Ok(_) => {}
                        Err(e) if unique_on(&e, "notifications.id") => {
                            return Ok(Err(NotificationStoreError::Taken));
                        }
                        Err(e) => return Err(store_err(e)),
                    }
                    // A newer notification of the same (thread, class) supersedes the older ones.
                    for word in &classes {
                        tx.execute(
                            "UPDATE notifications SET superseded = 1 \
                             WHERE owner = ?1 AND thread = ?2 AND id <> ?3 AND kind = ?4",
                            params![owner, thread, id, word],
                        )
                        .map_err(store_err)?;
                    }
                    let row = tx
                        .query_row(
                            &select,
                            params![owner, thread, cause, kind],
                            notification_row,
                        )
                        .map_err(store_err)?;
                    Ok(Ok((row, true)))
                })
            })
            .await
            .map_err(port_err)??;
        Ok(Recorded {
            notification: notification_of(row)?,
            fresh,
        })
    }

    async fn withdraw_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
        class: NotifyClass,
    ) -> Result<u32, NotificationStoreError> {
        let (owner, thread) = (owner.as_str().to_owned(), thread.0.to_string());
        let classes = class_words(class);
        let changed = self
            .call(move |conn| {
                write(conn, |tx| {
                    let mut changed = 0usize;
                    for word in &classes {
                        changed += tx
                            .execute(
                                "UPDATE notifications SET superseded = 1 \
                                 WHERE owner = ?1 AND thread = ?2 AND kind = ?3 AND superseded = 0",
                                params![owner, thread, word],
                            )
                            .map_err(store_err)?;
                    }
                    Ok(changed)
                })
            })
            .await
            .map_err(port_err)?;
        u32::try_from(changed)
            .map_err(|_| NotificationStoreError::internal("too many notifications changed"))
    }

    async fn get_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        now: Timestamp,
    ) -> Result<Option<Notification>, NotificationStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.0.to_string());
        let now = to_db(now).map_err(port_err)?;
        let row: Option<NotificationRow> = self
            .call(move |conn| {
                conn.query_row(
                    &format!(
                        "SELECT {NOTIFICATION_COLUMNS} FROM notifications \
                         WHERE id = ?1 AND owner = ?2 AND (expires IS NULL OR expires > ?3)"
                    ),
                    params![id, owner, now],
                    notification_row,
                )
                .optional()
                .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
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
        let (owner, device, thread) = (
            owner.as_str().to_owned(),
            device.0.to_string(),
            thread.0.to_string(),
        );
        let (until, now) = (
            to_db(until).map_err(port_err)?,
            to_db(now).map_err(port_err)?,
        );
        let renewed = self
            .call(move |conn| {
                write(conn, |tx| -> Result<bool, StoreError> {
                    if read_device(tx, &owner, &device)?.is_none() {
                        return Ok(false);
                    }
                    tx.execute(
                        "DELETE FROM notification_presence WHERE owner = ?1 AND lapses_at <= ?2",
                        params![owner, now],
                    )
                    .map_err(store_err)?;
                    tx.execute(
                        "INSERT INTO notification_presence (owner, device, thread, lapses_at) \
                         VALUES (?1, ?2, ?3, ?4) \
                         ON CONFLICT (device, thread) DO UPDATE SET lapses_at = excluded.lapses_at",
                        params![owner, device, thread, until],
                    )
                    .map_err(store_err)?;
                    Ok(true)
                })
            })
            .await
            .map_err(port_err)?;
        if renewed {
            Ok(())
        } else {
            Err(NotificationStoreError::NotFound)
        }
    }

    async fn clear_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        let (owner, device, thread) = (
            owner.as_str().to_owned(),
            device.0.to_string(),
            thread.0.to_string(),
        );
        self.call(move |conn| {
            conn.execute(
                "DELETE FROM notification_presence \
                 WHERE owner = ?1 AND device = ?2 AND thread = ?3",
                params![owner, device, thread],
            )
            .map(|_| ())
            .map_err(store_err)
        })
        .await
        .map_err(port_err)
    }

    async fn is_present(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        now: Timestamp,
    ) -> Result<bool, NotificationStoreError> {
        let (owner, device, thread) = (
            owner.as_str().to_owned(),
            device.0.to_string(),
            thread.0.to_string(),
        );
        let now = to_db(now).map_err(port_err)?;
        let held: Option<i64> = self
            .call(move |conn| {
                conn.query_row(
                    "SELECT 1 FROM notification_presence \
                     WHERE owner = ?1 AND device = ?2 AND thread = ?3 AND lapses_at > ?4",
                    params![owner, device, thread, now],
                    |r| r.get(0),
                )
                .optional()
                .map_err(store_err)
            })
            .await
            .map_err(port_err)?;
        Ok(held.is_some())
    }

    async fn erase_thread_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        let (owner, thread) = (owner.as_str().to_owned(), thread.0.to_string());
        self.call(move |conn| {
            write(conn, |tx| {
                for sql in [
                    "DELETE FROM notifications WHERE owner = ?1 AND thread = ?2",
                    "DELETE FROM notification_thread_levels WHERE owner = ?1 AND thread = ?2",
                    "DELETE FROM notification_presence WHERE owner = ?1 AND thread = ?2",
                ] {
                    tx.execute(sql, params![owner, thread]).map_err(store_err)?;
                }
                Ok(())
            })
        })
        .await
        .map_err(port_err)
    }

    async fn erase_owner_notifications(
        &self,
        owner: &UserId,
    ) -> Result<(), NotificationStoreError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                for sql in [
                    "DELETE FROM notifications WHERE owner = ?1",
                    "DELETE FROM notification_thread_levels WHERE owner = ?1",
                    "DELETE FROM notification_settings WHERE owner = ?1",
                    "DELETE FROM notification_presence WHERE owner = ?1",
                    "DELETE FROM notification_devices WHERE owner = ?1",
                ] {
                    tx.execute(sql, [&owner]).map_err(store_err)?;
                }
                Ok(())
            })
        })
        .await
        .map_err(port_err)
    }
}

fn uuid_of(text: &str) -> Result<Uuid, NotificationStoreError> {
    Uuid::parse_str(text).map_err(|_| corrupt_row())
}

fn time_of(us: i64) -> Result<Timestamp, NotificationStoreError> {
    from_db(us).map(ts).map_err(port_err)
}

fn device_of(row: DeviceRow) -> Result<Device, NotificationStoreError> {
    let (id, channel, platform, label, created_at, last_push_at) = row;
    Ok(Device {
        id: DeviceId(uuid_of(&id)?),
        channel: Channel::parse(&channel).ok_or_else(corrupt_row)?,
        platform: Platform::parse(&platform).ok_or_else(corrupt_row)?,
        label: DeviceLabel::new(&label).map_err(corrupt)?,
        created_at: time_of(created_at)?,
        last_push_at: last_push_at.map(time_of).transpose()?,
    })
}

fn notification_of(row: NotificationRow) -> Result<Notification, NotificationStoreError> {
    let (id, kind, thread, count, cause, at, expires, superseded) = row;
    Ok(Notification {
        id: NotificationId(uuid_of(&id)?),
        kind: parse_notify_kind(&kind).ok_or_else(corrupt_row)?,
        thread: ThreadId(uuid_of(&thread)?),
        count: u32::try_from(count).map_err(|_| corrupt_row())?,
        cause,
        at: time_of(at)?,
        expires: expires.map(time_of).transpose()?,
        superseded,
    })
}

fn corrupt_row() -> NotificationStoreError {
    NotificationStoreError::internal("a row of the notification store does not decode")
}

fn corrupt(_: orch_ports::BadValue) -> NotificationStoreError {
    corrupt_row()
}

fn port_err(err: StoreError) -> NotificationStoreError {
    match err {
        StoreError::Unavailable { source } => {
            NotificationStoreError::unavailable("the database is busy; try again")
                .with_source(source)
        }
        StoreError::Internal { source } => {
            NotificationStoreError::internal("the database refused the request").with_source(source)
        }
        _ => NotificationStoreError::internal("the database refused the request"),
    }
}
