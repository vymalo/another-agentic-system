//! `GithubDeliveryLedger` over Postgres (ADR 0136, migration `0083`).
//!
//! **A delivery is one transaction.** It takes the App's advisory lock (`pg_advisory_xact_lock` on the hook), so two
//! replicas that race on one App count and insert one after the other, and the limits hold:
//!
//! 1. delete the App's rows older than the retention;
//! 2. look for a row with this delivery id or this body digest: a duplicate writes nothing;
//! 3. count the last hour (acted on, starts, starts by this sender) and lower the decision past a limit
//!    ([`orch_ports::effective`], the rule the memory adapter shares);
//! 4. insert the delivery, and the inbox row the caller builds for the decision that stands;
//! 5. commit, then `NOTIFY` the inbox.
//!
//! Every value is a bound parameter. Nothing of a body is stored: a digest and the sender's login.

use futures::future::BoxFuture;
use jiff::Timestamp;
use orch_ports::{
    Counts, GithubAppsError, GithubDeliveryLedger, GithubLimits, Ingested, NewDelivery, RowFor,
    effective,
};

use crate::codec::to_db;
use crate::sql::query;
use crate::store::PgStore;

fn failed(e: impl std::fmt::Display) -> GithubAppsError {
    GithubAppsError(e.to_string())
}

impl PgStore {
    async fn ingest_github(
        &self,
        d: NewDelivery,
        limits: GithubLimits,
        now: Timestamp,
        row: RowFor<'_>,
    ) -> Result<Ingested, GithubAppsError> {
        let mut tx = self.pool().begin().await.map_err(failed)?;
        let outcome = async {
            query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
                .bind(d.hook.as_str())
                .execute(&mut *tx)
                .await?;
            let keep_from = now
                .checked_sub(jiff::SignedDuration::try_from(d.retain).unwrap_or(jiff::SignedDuration::MAX))
                .unwrap_or(Timestamp::MIN);
            query("DELETE FROM github_deliveries WHERE hook = $1 AND received_at < $2")
                .bind(d.hook.as_str())
                .bind(to_db(keep_from))
                .execute(&mut *tx)
                .await?;
            let seen = query(
                "SELECT 1 FROM github_deliveries WHERE hook = $1 AND (delivery_id = $2 OR digest = $3)",
            )
            .bind(d.hook.as_str())
            .bind(d.delivery_id.as_str())
            .bind(d.digest.as_str())
            .fetch_optional(&mut *tx)
            .await?;
            if seen.is_some() {
                return Ok::<_, crate::sql::SqlError>(None);
            }
            let hour_ago = now
                .checked_sub(jiff::SignedDuration::from_secs(3600))
                .unwrap_or(Timestamp::MIN);
            let counted = query(
                "SELECT \
                   count(*) FILTER (WHERE decision <> 'ignored') AS acted, \
                   count(*) FILTER (WHERE decision = 'start') AS starts, \
                   count(*) FILTER (WHERE decision = 'start' AND sender IS NOT DISTINCT FROM $3) AS sender_starts \
                 FROM github_deliveries WHERE hook = $1 AND received_at >= $2",
            )
            .bind(d.hook.as_str())
            .bind(to_db(hour_ago))
            .bind(d.sender.as_deref())
            .fetch_one(&mut *tx)
            .await?;
            let count = |col: &str| -> u32 {
                counted
                    .try_get::<_, i64>(col)
                    .ok()
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(u32::MAX)
            };
            let counts = Counts {
                acted: count("acted"),
                starts: count("starts"),
                sender_starts: count("sender_starts"),
            };
            let decision = effective(d.wanted, counts, limits);
            query(
                "INSERT INTO github_deliveries (hook, delivery_id, digest, received_at, event, sender, decision) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(d.hook.as_str())
            .bind(d.delivery_id.as_str())
            .bind(d.digest.as_str())
            .bind(to_db(now))
            .bind(d.event.as_str())
            .bind(d.sender.as_deref())
            .bind(decision.as_str())
            .execute(&mut *tx)
            .await?;
            Ok(Some(decision))
        }
        .await;
        let decision = match outcome {
            Ok(Some(decision)) => decision,
            Ok(None) => {
                let _ = tx.rollback().await;
                return Ok(Ingested::Duplicate);
            }
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(failed(e));
            }
        };
        if let Some(new) = row(decision) {
            let payload = serde_json::to_value(&new.payload).map_err(failed)?;
            let inserted = query(
                "INSERT INTO inbox (id, source, idempotency_key, kind, payload, correlation, status, \
                 available_at, created_at, updated_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7, $7, $7) \
                 ON CONFLICT (source, idempotency_key) DO NOTHING",
            )
            .bind(new.id.0)
            .bind(new.source.as_str())
            .bind(new.idempotency_key.as_str())
            .bind(new.payload.kind())
            .bind(payload)
            .bind(new.correlation.as_deref())
            .bind(to_db(now))
            .execute(&mut *tx)
            .await;
            if let Err(e) = inserted {
                let _ = tx.rollback().await;
                return Err(failed(e));
            }
            if let Err(e) = crate::store::notify_inbox(&mut *tx).await {
                let _ = tx.rollback().await;
                return Err(failed(e));
            }
        }
        tx.commit().await.map_err(failed)?;
        Ok(Ingested::Stored { decision })
    }
}

impl GithubDeliveryLedger for PgStore {
    fn ingest<'a>(
        &'a self,
        delivery: NewDelivery,
        limits: GithubLimits,
        now: Timestamp,
        row: RowFor<'a>,
    ) -> BoxFuture<'a, Result<Ingested, GithubAppsError>> {
        Box::pin(self.ingest_github(delivery, limits, now, row))
    }
}
