//! Conversions between the port types and their column representations.

use jiff::{Timestamp, Unit};
use orch_core::{
    Actor, AgentId, AgentTarget, ChildOf, Event, EventBody, ForkedFrom, Job, NONCE_LEN, ShareLevel,
    ShareNonce, ThreadId, ThreadRecord, ThreadShare, UserId,
};
use orch_ports::{
    AgentBinding, InboxId, InboxItem, OutboxId, OutboxItem, OutboxPayload, StoreError,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio_postgres::Row as PgRow;
use tokio_postgres::types::FromSql;

use crate::error::store_err;

/// Column list of `threads`, in the order [`thread_from_row`] reads them by name.
macro_rules! thread_cols {
    () => {
        "id, owner, title, description, agent_id, release, state, job, version, last_seq, \
         created_at, updated_at, forked_from, forked_at, fork_kind, visibility, share_nonce, \
         shared_at, pinned_at, archived_at, rail_parent, rail_rank, child_of, child_session, temporary, main, hook_origin"
    };
}

/// Column list of `outbox` (without `ord`).
macro_rules! outbox_cols {
    () => {
        "id, thread_id, kind, payload, status, attempts, next_attempt_at, lease_owner, \
         lease_until, sent_at, task_id, last_error, created_at, refunded"
    };
}

/// Column list of `inbox`.
macro_rules! inbox_cols {
    () => {
        "id, source, idempotency_key, kind, payload, correlation, status, available_at, \
         attempts, refunded, lease_owner, lease_until, parked_at, last_error, created_at, updated_at"
    };
}

pub(crate) use {inbox_cols, outbox_cols, thread_cols};

/// Postgres stores microseconds; rounding up front makes what we return equal what we stored.
pub(crate) fn ts(t: Timestamp) -> Timestamp {
    t.round(Unit::Microsecond).unwrap_or(t)
}

/// What is bound for a time: [`ts`] of it. `tokio-postgres` writes a `Timestamp` by truncating
/// it to the microsecond (toward 2000-01-01), where [`ts`] rounds it to the nearest, and the store
/// returns [`ts`] of the time it was given: so it stores that, and what it returns is what it
/// stored.
pub(crate) fn to_db(t: Timestamp) -> Timestamp {
    ts(t)
}

/// The snake_case wire spelling of a unit-variant enum, as stored in a text column.
pub(crate) fn enum_str<T: Serialize>(value: &T) -> Result<String, StoreError> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => Ok(s),
        Ok(other) => Err(StoreError::corrupt(format!(
            "enum did not serialise to a string: {other}"
        ))),
        Err(e) => Err(StoreError::corrupt_with("enum does not serialise", e)),
    }
}

pub(crate) fn parse_enum<T: DeserializeOwned>(what: &str, s: &str) -> Result<T, StoreError> {
    serde_json::from_value(serde_json::Value::String(s.to_owned()))
        .map_err(|e| StoreError::corrupt_with(format!("unknown {what} {s:?}"), e))
}

pub(crate) fn get_ts(row: &PgRow, col: &str) -> Result<Timestamp, StoreError> {
    row.try_get::<_, Timestamp>(col).map_err(store_err)
}

pub(crate) fn get_ts_opt(row: &PgRow, col: &str) -> Result<Option<Timestamp>, StoreError> {
    row.try_get::<_, Option<Timestamp>>(col).map_err(store_err)
}

pub(crate) fn get<'r, T: FromSql<'r>>(row: &'r PgRow, col: &str) -> Result<T, StoreError> {
    row.try_get(col).map_err(store_err)
}

pub(crate) fn thread_from_row(row: &PgRow) -> Result<ThreadRecord, StoreError> {
    let state: String = get(row, "state")?;
    let job: serde_json::Value = get(row, "job")?;
    let job: Job =
        serde_json::from_value(job).map_err(|e| StoreError::corrupt_with("thread job", e))?;
    let fork_kind: Option<String> = get(row, "fork_kind")?;
    let forked_at: Option<i64> = get(row, "forked_at")?;
    let forked_from = match (fork_kind, forked_at) {
        (Some(kind), Some(seq)) => Some(ForkedFrom {
            thread_id: get::<Option<uuid::Uuid>>(row, "forked_from")?.map(ThreadId),
            seq,
            kind: parse_enum("fork kind", &kind)?,
        }),
        (None, None) => None,
        _ => {
            return Err(StoreError::corrupt(
                "a thread row has half of a fork origin",
            ));
        }
    };
    let share = share_from_row(row)?;
    let child_of = match (
        get::<Option<uuid::Uuid>>(row, "child_of")?,
        get::<Option<String>>(row, "child_session")?,
    ) {
        (Some(parent), Some(session)) => Some(ChildOf {
            thread: ThreadId(parent),
            session,
        }),
        (None, None) => None,
        _ => {
            return Err(StoreError::corrupt(
                "a thread row has half of a child_of (parent and session disagree)",
            ));
        }
    };
    Ok(ThreadRecord {
        id: ThreadId(get(row, "id")?),
        owner: UserId::new(&get::<String>(row, "owner")?),
        title: get(row, "title")?,
        description: get::<Option<String>>(row, "description")?.filter(|d| !d.is_empty()),
        target: AgentTarget {
            agent_id: AgentId::new(get::<String>(row, "agent_id")?),
            release: get(row, "release")?,
        },
        state: parse_enum("thread state", &state)?,
        job,
        version: get(row, "version")?,
        forked_from,
        share,
        pinned_at: get_ts_opt(row, "pinned_at")?,
        archived_at: get_ts_opt(row, "archived_at")?,
        rail_parent: get::<Option<uuid::Uuid>>(row, "rail_parent")?.map(ThreadId),
        child_of,
        rail_rank: get(row, "rail_rank")?,
        temporary: get(row, "temporary")?,
        main: get(row, "main")?,
        hook: hook_from(get::<Option<String>>(row, "hook_origin")?)?,
        last_seq: get(row, "last_seq")?,
        created_at: get_ts(row, "created_at")?,
        updated_at: get_ts(row, "updated_at")?,
    })
}

/// The `hook_origin` of a thread row: none for a thread no webhook started; a text that is not an origin is a
/// corrupt row, never a thread that is listed as an ordinary one.
fn hook_from(text: Option<String>) -> Result<Option<orch_core::HookOrigin>, StoreError> {
    text.map(|t| {
        orch_core::HookOrigin::from_text(&t)
            .ok_or_else(|| StoreError::corrupt("a thread row has a hook_origin that is not one"))
    })
    .transpose()
}

/// The share a thread row holds (ADR 0040): none while it is private, and for a shared thread the
/// level, the nonce and when it was set. The table's constraint says the three come together; a row
/// that breaks it is corrupt, not private, so that nothing is ever served by a half of a share.
fn share_from_row(row: &PgRow) -> Result<Option<ThreadShare>, StoreError> {
    let visibility: String = get(row, "visibility")?;
    let nonce: Option<Vec<u8>> = get(row, "share_nonce")?;
    let shared_at = get_ts_opt(row, "shared_at")?;
    match (visibility.as_str(), nonce, shared_at) {
        ("private", None, None) => Ok(None),
        (level @ ("internal" | "public"), Some(nonce), Some(shared_at)) => {
            let bytes: [u8; NONCE_LEN] = nonce
                .try_into()
                .map_err(|_| StoreError::corrupt("a share nonce is not 16 bytes"))?;
            Ok(Some(ThreadShare {
                level: parse_enum::<ShareLevel>("share level", level)?,
                nonce: ShareNonce::new(bytes),
                shared_at,
            }))
        }
        _ => Err(StoreError::corrupt(
            "a thread row has half of a share (visibility, nonce and time disagree)",
        )),
    }
}

pub(crate) fn event_from_row(thread: ThreadId, row: &PgRow) -> Result<Event, StoreError> {
    let kind: String = get(row, "kind")?;
    let actor: serde_json::Value = get(row, "actor")?;
    let data: serde_json::Value = get(row, "data")?;
    let mut body = EventBody::from_parts(parse_enum("event kind", &kind)?, data)
        .map_err(|e| StoreError::corrupt_with("event data", e))?;
    let actor: Actor =
        serde_json::from_value(actor).map_err(|e| StoreError::corrupt_with("event actor", e))?;
    if let EventBody::UserMessage(m) = &mut body {
        // A user message the log does not mark, written under a GitHub delivery's key, reads as a background
        // notification: derived on read, nothing is rewritten. A query that does not select the key (a search, a
        // usage read) leaves the message as written.
        let key: Option<String> = row.try_get("idempotency_key").ok().flatten();
        m.source = m.source_of(&actor, key.as_deref());
    }
    Ok(Event {
        seq: get(row, "seq")?,
        thread_id: thread,
        at: get_ts(row, "at")?,
        actor,
        body,
    })
}

pub(crate) fn binding_from_row(row: &PgRow) -> Result<AgentBinding, StoreError> {
    let task_state: Option<String> = get(row, "task_state")?;
    Ok(AgentBinding {
        thread_id: ThreadId(get(row, "thread_id")?),
        agent_id: AgentId::new(get::<String>(row, "agent_id")?),
        context_id: get(row, "context_id")?,
        task_id: get(row, "task_id")?,
        task_state: task_state
            .map(|s| parse_enum("task state", &s))
            .transpose()?,
        revision: get(row, "revision")?,
    })
}

pub(crate) fn outbox_from_row(row: &PgRow) -> Result<OutboxItem, StoreError> {
    let kind: String = get(row, "kind")?;
    let status: String = get(row, "status")?;
    let mut payload: serde_json::Value = get(row, "payload")?;
    // A cancel row written before it named its job (ADR 0020) is the bare string `"cancel"`: the
    // current job's.
    if payload.as_str() == Some("cancel") {
        payload = serde_json::json!({"cancel": {}});
    }
    let payload: OutboxPayload = serde_json::from_value(payload)
        .map_err(|e| StoreError::corrupt_with("outbox payload", e))?;
    let attempts: i32 = get(row, "attempts")?;
    let refunded: i32 = get(row, "refunded")?;
    Ok(OutboxItem {
        id: OutboxId(get(row, "id")?),
        thread_id: ThreadId(get(row, "thread_id")?),
        kind: parse_enum("outbox kind", &kind)?,
        payload,
        status: parse_enum("outbox status", &status)?,
        attempts: u32::try_from(attempts).unwrap_or(0),
        refunded: u32::try_from(refunded).unwrap_or(0),
        sent_at: get_ts_opt(row, "sent_at")?,
        task_id: get(row, "task_id")?,
        next_attempt_at: get_ts(row, "next_attempt_at")?,
        lease_owner: get(row, "lease_owner")?,
        lease_until: get_ts_opt(row, "lease_until")?,
        last_error: get(row, "last_error")?,
        created_at: get_ts(row, "created_at")?,
    })
}

pub(crate) fn inbox_from_row(row: &PgRow) -> Result<InboxItem, StoreError> {
    let status: String = get(row, "status")?;
    let attempts: i32 = get(row, "attempts")?;
    let refunded: i32 = get(row, "refunded")?;
    Ok(InboxItem {
        id: InboxId(get(row, "id")?),
        source: get(row, "source")?,
        idempotency_key: get(row, "idempotency_key")?,
        kind: get(row, "kind")?,
        // Left as JSON: a row this build cannot read must not fail the claim of its batch.
        payload: get(row, "payload")?,
        correlation: get(row, "correlation")?,
        status: parse_enum("inbox status", &status)?,
        available_at: get_ts(row, "available_at")?,
        attempts: u32::try_from(attempts).unwrap_or(0),
        refunded: u32::try_from(refunded).unwrap_or(0),
        lease_owner: get(row, "lease_owner")?,
        lease_until: get_ts_opt(row, "lease_until")?,
        parked_at: get_ts_opt(row, "parked_at")?,
        last_error: get(row, "last_error")?,
        created_at: get_ts(row, "created_at")?,
        updated_at: get_ts(row, "updated_at")?,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use bytes::BytesMut;
    use tokio_postgres::types::{ToSql as _, Type};

    use super::*;

    /// What the server receives for `t`, read back as the server would answer it.
    fn sent(t: Timestamp) -> Timestamp {
        let mut buf = BytesMut::new();
        t.to_sql(&Type::TIMESTAMPTZ, &mut buf).unwrap();
        Timestamp::from_sql(&Type::TIMESTAMPTZ, &buf).unwrap()
    }

    #[test]
    fn a_time_is_rounded_before_the_driver_truncates_it() {
        let t: Timestamp = "2026-01-01T00:00:00.0000009Z".parse().unwrap();
        let up: Timestamp = "2026-01-01T00:00:00.000001Z".parse().unwrap();
        assert_eq!(
            sent(t),
            "2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap(),
            "the driver truncates"
        );
        assert_eq!(ts(t), up, "the store returns the rounded time");
        assert_eq!(sent(to_db(t)), ts(t), "and stores it");
    }
}
