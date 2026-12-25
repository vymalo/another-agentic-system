//! `GET /metrics`: the outbox queue as Prometheus text, for dashboards and for autoscaling a
//! worker pool on the backlog (KEDA, see `docs/orchestrator.md`, "Observability and scaling").
//!
//! The text exposition format is written by hand: four samples do not justify a metrics
//! crate. The numbers are read from the store on every scrape, so they are the same whichever
//! replica answers, and a scrape costs one aggregate query over the open rows.

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use jiff::Timestamp;
use orch_app::{
    AnswerReportStats, ChildSessionStats, ClientStats, DeleteStats, HistoryStats, LoadStats,
    PoolReading, RetentionStats, SafetyStopStats, SharingStats, TierStats, UsageStats,
};
use orch_ports::{OutboxStats, Ports};

use crate::ApiState;

/// The Prometheus text exposition format, version 0.0.4.
const CONTENT_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";

/// The exposition text for `stats` as of `now`. Pure: the age is whole seconds of `now` minus
/// the oldest due row's due time (never negative, `0` when nothing is due).
pub(crate) fn render(stats: &OutboxStats, now: Timestamp) -> String {
    let age = stats
        .oldest_due_at
        .map_or(0, |due| now.duration_since(due).as_secs().max(0));
    format!(
        "# HELP orch_outbox_rows Open outbox rows by state.\n\
         # TYPE orch_outbox_rows gauge\n\
         orch_outbox_rows{{state=\"due\"}} {due}\n\
         orch_outbox_rows{{state=\"waiting\"}} {waiting}\n\
         orch_outbox_rows{{state=\"leased\"}} {leased}\n\
         # HELP orch_outbox_oldest_due_age_seconds Age of the oldest due outbox row, 0 when none.\n\
         # TYPE orch_outbox_oldest_due_age_seconds gauge\n\
         orch_outbox_oldest_due_age_seconds {age}\n",
        due = stats.due,
        waiting = stats.waiting,
        leased = stats.leased,
    )
}

/// The counters of sharing (ADR 0040, section 11), for this process: how many times a share
/// changed, by action, and how many times a shared thread was opened, by the visibility it was
/// served at. They count what happened and say nothing of who: a log of who read a conversation
/// would itself be personal data of the readers.
pub(crate) fn render_sharing(stats: &SharingStats) -> String {
    let mut out = String::from(
        "# HELP share_changes_total Changes of a thread's share by its owner, by action.\n\
         # TYPE share_changes_total counter\n",
    );
    for (action, n) in stats.changes {
        out.push_str(&format!(
            "share_changes_total{{action=\"{}\"}} {n}\n",
            action.as_str()
        ));
    }
    out.push_str(&format!(
        "# HELP shared_reads_total Times a shared thread was opened through its link, by the visibility it was served at.\n\
         # TYPE shared_reads_total counter\n\
         shared_reads_total{{visibility=\"internal\"}} {}\n\
         shared_reads_total{{visibility=\"public\"}} {}\n",
        stats.reads_internal, stats.reads_public
    ));
    out
}

/// What deleting threads counts and gauges (ADR 0043): `threads_deleted_total` (threads erased by
/// this process, edits included), `late_input_dropped_total{source}` (results and rows the
/// dispatcher or the inbox worker held for a thread that was deleted meanwhile, dropped and never
/// retried) and `thread_purges_pending` (threads deleted whose files are not yet erased, over every
/// replica's rows). None of them names a thread or a person. The two counters are this process's
/// own; only the gauge is read from the store, so `pending` is `None` when the store cannot say
/// and the gauge alone is left out.
pub(crate) fn render_deleting(stats: &DeleteStats, pending: Option<u64>) -> String {
    let mut out = format!(
        "# HELP threads_deleted_total Threads deleted by this process, the edits of a deleted thread included.\n\
         # TYPE threads_deleted_total counter\n\
         threads_deleted_total {}\n\
         # HELP late_input_dropped_total Results and rows held for a thread that was deleted meanwhile, dropped and never retried, by where.\n\
         # TYPE late_input_dropped_total counter\n",
        stats.threads_deleted
    );
    for (source, n) in stats.late_input_dropped {
        out.push_str(&format!(
            "late_input_dropped_total{{source=\"{}\"}} {n}\n",
            source.as_str()
        ));
    }
    if let Some(pending) = pending {
        out.push_str(&format!(
            "# HELP thread_purges_pending Deleted threads whose files are still to be erased.\n\
             # TYPE thread_purges_pending gauge\n\
             thread_purges_pending {pending}\n"
        ));
    }
    out
}

/// What erasing accounts counts (ADR 0098, decision 7): `accounts_erased_total`, the accounts this process
/// erased. It names nobody, and nothing keeps that a given person was erased.
pub(crate) fn render_accounts(erased: u64) -> String {
    format!(
        "# HELP accounts_erased_total Accounts erased by this process (ADR 0098).\n\
         # TYPE accounts_erased_total counter\n\
         accounts_erased_total {erased}\n"
    )
}

/// What the token usage reports count (ADR 0056): `usage_reports_dropped_total{reason}`, the reports
/// this process did not log, `invalid` (they broke the `usage/v1` contract) or `job_limit` (a valid
/// call report past the job's bound), and the `sandbox` members it left out of totals it did log,
/// `sandbox_invalid` (the member broke the contract; the tokens beside it were kept). It names no
/// thread and no agent. And `usage_tasks_swept_total`, the tasks of the usage ledger this process's
/// retention sweep removed (ADR 0065).
pub(crate) fn render_usage(stats: &UsageStats) -> String {
    let mut out = String::from(
        "# HELP usage_reports_dropped_total Token usage reports (usage/v1) that were not logged, or sandbox members left out of logged totals, by why.\n\
         # TYPE usage_reports_dropped_total counter\n",
    );
    for (reason, n) in stats.reports_dropped {
        out.push_str(&format!(
            "usage_reports_dropped_total{{reason=\"{}\"}} {n}\n",
            reason.as_str()
        ));
    }
    out.push_str(&format!(
        "# HELP usage_tasks_swept_total Tasks of the usage ledger removed by this process's retention sweep (ADR 0065).\n\
         # TYPE usage_tasks_swept_total counter\n\
         usage_tasks_swept_total {}\n",
        stats.tasks_swept
    ));
    out
}

/// The cloud agents the platform holds with no row here, as this process's last report counted them:
/// `cloud_agents_without_row`, a gauge with no label. Left out when the process cannot say, so an unknown
/// is never a zero.
pub(crate) fn render_cloud_agents(without_row: Option<u64>) -> String {
    without_row.map_or_else(String::new, |n| {
        format!(
            "# HELP cloud_agents_without_row Cloud agents on the platform that no row here names, at this process's last complete report.\n\
             # TYPE cloud_agents_without_row gauge\n\
             cloud_agents_without_row {n}\n"
        )
    })
}

/// What the retention sweeps removed (ADR 0094): `retention_removed_total{class}`, the class one of
/// `threads`, `inbox`, `watches`, `agent_journal`, `files_by_age` and `orphan_files`. Every class
/// is listed, at `0` before its first removal. The class is the only label: no thread, person,
/// agent or path.
pub(crate) fn render_retention(stats: &RetentionStats) -> String {
    let mut out = String::from(
        "# HELP retention_removed_total Rows, runs and objects removed by this process's retention sweeps, by class of data.\n\
         # TYPE retention_removed_total counter\n",
    );
    for (class, n) in stats.removed {
        out.push_str(&format!(
            "retention_removed_total{{class=\"{}\"}} {n}\n",
            class.as_str()
        ));
    }
    out
}

/// What the reports on an answer count: `answer_reports_total{home,kind}`, the reports this process kept. `home`
/// is `cloud` or `device`, `kind` the reason chip (`wrong`, `harmful`, `unhelpful`, `other`); every pair is
/// listed, at `0` before its first report. Counts only: no thread, person, model or text is ever a label.
pub(crate) fn render_answer_reports(stats: &AnswerReportStats) -> String {
    let mut out = String::from(
        "# HELP answer_reports_total Reports on an answer kept by this process, by where the thread lives and the reason.\n\
         # TYPE answer_reports_total counter\n",
    );
    for (home, kind, n) in stats.made {
        out.push_str(&format!(
            "answer_reports_total{{home=\"{}\",kind=\"{}\"}} {n}\n",
            home.as_str(),
            kind.as_str()
        ));
    }
    out
}

/// The runs a safety check stopped: `orch_safety_stops_total{check}`, the stops this process recorded. `check` is a word of
/// a closed set (`cpu_guard`), listed at `0` before its first stop, so that an alert can read an increase. Counts
/// only: no person, thread or agent is ever a label.
pub(crate) fn render_safety_stops(stats: &SafetyStopStats) -> String {
    let mut out = String::from(
        "# HELP orch_safety_stops_total Runs that a safety check of the agent's host stopped, recorded by this process, by check.\n\
         # TYPE orch_safety_stops_total counter\n",
    );
    for (check, n) in stats.recorded {
        out.push_str(&format!(
            "orch_safety_stops_total{{check=\"{}\"}} {n}\n",
            check.as_str()
        ));
    }
    out
}

/// What stops and holds schedules (the design "API key roles and schedule binding"): `schedules_stopped_total{reason}`,
/// the schedules this process stopped, by `key_gone`, `key_expired`, `permission_lost`, `person_erased` or `missed`; and
/// `schedules_held_total{reason}`, the firings held or refused for a reason of the moment (the schedule stays
/// active), by `blocked`, `roles_stale`, `allowance`, `agent_unavailable` or `other`. Every reason is listed, at `0`
/// before its first. No schedule, person or key is a label.
pub(crate) fn render_schedules(stats: &orch_app::ScheduleStats) -> String {
    let mut out = String::from(
        "# HELP schedules_stopped_total Schedules this process stopped, by why (a reason of authority).\n\
         # TYPE schedules_stopped_total counter\n",
    );
    for (reason, n) in stats.stopped {
        out.push_str(&format!(
            "schedules_stopped_total{{reason=\"{}\"}} {n}\n",
            reason.as_str()
        ));
    }
    out.push_str(
        "# HELP schedules_held_total Firings of schedules held or refused for a reason of the moment, by why. The schedule stays active.\n\
         # TYPE schedules_held_total counter\n",
    );
    for (reason, n) in stats.held {
        out.push_str(&format!(
            "schedules_held_total{{reason=\"{}\"}} {n}\n",
            reason.as_str()
        ));
    }
    out.push_str(&format!(
        "# HELP schedules_fired_total Firings of schedules whose message was accepted by this process.\n\
         # TYPE schedules_fired_total counter\n\
         schedules_fired_total {}\n",
        stats.fired
    ));
    out
}

/// What this process counts of API keys: `api_keys_created_total{roles_mode}` (`snapshot`, `follow`),
/// `api_keys_revoked_total` (keys their maker revoked) and `api_key_auth_total{result}` (`ok`, `invalid`,
/// `unavailable`: bearers shaped like a key that were checked). No key, person or scope is a label.
pub(crate) fn render_api_keys(stats: &orch_app::ApiKeyStats) -> String {
    let mut out = String::from(
        "# HELP api_keys_created_total API keys made by this process, by roles mode.\n\
         # TYPE api_keys_created_total counter\n",
    );
    for (mode, n) in stats.created {
        out.push_str(&format!(
            "api_keys_created_total{{roles_mode=\"{}\"}} {n}\n",
            mode.as_str()
        ));
    }
    out.push_str(&format!(
        "# HELP api_keys_revoked_total API keys revoked by their maker through this process.\n\
         # TYPE api_keys_revoked_total counter\n\
         api_keys_revoked_total {}\n\
         # HELP api_key_auth_total API key bearers checked by this process, by result.\n\
         # TYPE api_key_auth_total counter\n",
        stats.revoked
    ));
    for (result, n) in stats.auth {
        out.push_str(&format!("api_key_auth_total{{result=\"{result}\"}} {n}\n"));
    }
    out
}

/// What this process counts by the kind of client the edge stamped (ADR 0119):
/// `threads_created_total{client}` and `user_messages_total{client}`, the label one of `phone`,
/// `desktop`, `web`, `agent` and `unknown` (no stamp, or a kind outside those four). They name no
/// device, no person and no thread: a device id is personal data and would be a label of unbounded
/// cardinality.
pub(crate) fn render_clients(stats: &ClientStats) -> String {
    let mut out = String::from(
        "# HELP threads_created_total Threads created by a person's request, a fork included, by the kind of client the edge stamped.\n\
         # TYPE threads_created_total counter\n",
    );
    for (client, n) in &stats.threads_created {
        out.push_str(&format!(
            "threads_created_total{{client=\"{client}\"}} {n}\n"
        ));
    }
    out.push_str(
        "# HELP user_messages_total Messages of people logged, by the kind of client the edge stamped.\n\
         # TYPE user_messages_total counter\n",
    );
    for (client, n) in &stats.user_messages {
        out.push_str(&format!("user_messages_total{{client=\"{client}\"}} {n}\n"));
    }
    out
}

/// What the access tier echoes count (ADR 0061): `access_tier_echoes_dropped_total`, the echoes of an
/// agent's task metadata that were not one of the four tiers and were dropped. It names no thread and
/// no agent.
pub(crate) fn render_tier(stats: &TierStats) -> String {
    format!(
        "# HELP access_tier_echoes_dropped_total Access tier echoes (access-tier/v1) that were not one of the four tiers.\n\
         # TYPE access_tier_echoes_dropped_total counter\n\
         access_tier_echoes_dropped_total {}\n\
         # HELP network_tier_echoes_dropped_total Network tier echoes (network-tier/v1) that were not one of the three tiers.\n\
         # TYPE network_tier_echoes_dropped_total counter\n\
         network_tier_echoes_dropped_total {}\n",
        stats.echoes_dropped, stats.network_echoes_dropped
    )
}

/// What the child sessions count (ADR 0072): `child_sessions_dropped_total{reason}`, the news about
/// sessions this process did not apply, by a closed set of reasons (`rejected`: the adapter refused
/// what the agent said; `malformed`: it failed the core's bounds; `ledger_full`: the parent notes
/// 256 sessions; `child_deleted`: the session's thread was deleted; `refused`: the thread cannot
/// have it; `foreign_context`: a followed round answered with a task of another context). It names no thread, no session and no agent.
pub(crate) fn render_child_sessions(stats: &ChildSessionStats) -> String {
    let mut out = String::from(
        "# HELP child_sessions_dropped_total News about child sessions (child-sessions/v1) that was not applied, by why.\n\
         # TYPE child_sessions_dropped_total counter\n",
    );
    for (reason, n) in stats.dropped {
        out.push_str(&format!(
            "child_sessions_dropped_total{{reason=\"{}\"}} {n}\n",
            reason.as_str()
        ));
    }
    out
}

/// What the history reads of this process cost (ADR 0059): pages answered, log events folded for
/// them and the time that took. `rate(history_fold_seconds_total) / rate(history_pages_total)` is
/// the mean cost of a page. They name no thread and no person.
pub(crate) fn render_history(stats: &HistoryStats) -> String {
    format!(
        "# HELP history_pages_total Pages of thread history answered.\n\
         # TYPE history_pages_total counter\n\
         history_pages_total {}\n\
         # HELP history_events_folded_total Log events folded for those pages.\n\
         # TYPE history_events_folded_total counter\n\
         history_events_folded_total {}\n\
         # HELP history_fold_seconds_total Seconds spent reading the log and folding it for those pages.\n\
         # TYPE history_fold_seconds_total counter\n\
         history_fold_seconds_total {}.{:06}\n",
        stats.pages,
        stats.events_folded,
        stats.fold_micros / 1_000_000,
        stats.fold_micros % 1_000_000,
    )
}

/// What this process carries now: `dispatcher_slots_in_use`, `dispatcher_slots_configured` and
/// `sse_subscribers_open`. Unlike the outbox gauges, which every replica reads from the store (so
/// aggregate them with `max`), these are this process's own: aggregate them with `sum`. A role
/// without a dispatcher reports 0 slots. No label, so none can hold a person, a thread, a token or a
/// secret.
pub(crate) fn render_load(stats: &LoadStats) -> String {
    format!(
        "# HELP dispatcher_slots_in_use Dispatcher slots busy with an outbox row, this process only (aggregate with sum).\n\
         # TYPE dispatcher_slots_in_use gauge\n\
         dispatcher_slots_in_use {}\n\
         # HELP dispatcher_slots_configured Dispatcher slots this process was configured with, 0 where no dispatcher runs (aggregate with sum).\n\
         # TYPE dispatcher_slots_configured gauge\n\
         dispatcher_slots_configured {}\n\
         # HELP sse_subscribers_open Server-sent-event streams open on this process now (aggregate with sum).\n\
         # TYPE sse_subscribers_open gauge\n\
         sse_subscribers_open {}\n",
        stats.slots_in_use, stats.slots_configured, stats.subscribers
    )
}

/// The database pools of this process: `db_pool_connections{pool,state}` (`in_use` and `idle`),
/// `db_pool_max_connections{pool}` and `db_pool_waiting{pool}`. The label `pool` is a fixed name
/// the binary chooses, so none holds a person or a thread. This process only: aggregate with `sum`.
/// Nothing is written when no pool is registered.
pub(crate) fn render_pools(pools: &[PoolReading]) -> String {
    if pools.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "# HELP db_pool_connections Database pool connections of this process, checked out (in_use) or held idle (aggregate with sum).\n\
         # TYPE db_pool_connections gauge\n",
    );
    for p in pools {
        out.push_str(&format!(
            "db_pool_connections{{pool=\"{0}\",state=\"in_use\"}} {1}\ndb_pool_connections{{pool=\"{0}\",state=\"idle\"}} {2}\n",
            p.pool, p.in_use, p.idle
        ));
    }
    out.push_str(
        "# HELP db_pool_max_connections The most connections the pool will hold (aggregate with sum).\n\
         # TYPE db_pool_max_connections gauge\n",
    );
    for p in pools {
        out.push_str(&format!(
            "db_pool_max_connections{{pool=\"{}\"}} {}\n",
            p.pool, p.max
        ));
    }
    out.push_str(
        "# HELP db_pool_waiting Callers waiting for a pool connection now (aggregate with sum).\n\
         # TYPE db_pool_waiting gauge\n",
    );
    for p in pools {
        out.push_str(&format!(
            "db_pool_waiting{{pool=\"{}\"}} {}\n",
            p.pool, p.waiting
        ));
    }
    out
}

pub(crate) async fn serve<P: Ports>(State(state): State<ApiState<P>>) -> Response {
    match state.app.outbox_stats().await {
        Ok((now, stats)) => {
            let mut text = render(&stats, now);
            text.push_str(&render_sharing(&state.app.sharing_stats()));
            // The purges are the one count that is the store's: a store that cannot say leaves
            // the gauge out, while the delete counters (this process's own) are still written,
            // and the scrape is still the outbox's (an alert on the gauge's absence is the
            // operator's).
            let pending = match state.app.purges_pending().await {
                Ok(pending) => Some(pending),
                Err(e) => {
                    tracing::warn!(error = %orch_core::report(&e), "cannot read the purges for /metrics");
                    None
                }
            };
            text.push_str(&render_deleting(&state.app.delete_stats(), pending));
            text.push_str(&render_accounts(state.app.accounts_erased()));
            text.push_str(&render_usage(&state.app.usage_stats()));
            text.push_str(&render_retention(&state.app.retention_stats()));
            text.push_str(&render_cloud_agents(state.app.cloud_agents_without_row()));
            text.push_str(&render_answer_reports(&state.app.answer_report_stats()));
            text.push_str(&render_safety_stops(&state.app.safety_stop_stats()));
            text.push_str(&render_schedules(&state.app.schedule_stats()));
            text.push_str(&render_api_keys(&state.app.api_key_stats()));
            text.push_str(&render_clients(&state.app.client_stats()));
            text.push_str(&render_tier(&state.app.tier_stats()));
            text.push_str(&render_child_sessions(&state.app.child_session_stats()));
            text.push_str(&render_history(&state.app.history_stats()));
            text.push_str(&render_load(&state.app.load_stats()));
            text.push_str(&render_pools(&state.app.pool_readings()));
            text.push_str(&state.rpc.render());
            text.push_str(&orch_ports::AgentMetrics::global().render());
            let mut response = text.into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(CONTENT_TYPE));
            response
        }
        Err(e) => {
            tracing::warn!(error = %orch_core::report(&e), "cannot read the outbox for /metrics");
            let mut response =
                (StatusCode::SERVICE_UNAVAILABLE, "store unavailable").into_response();
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            );
            response
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use jiff::SignedDuration;

    use super::*;

    fn now() -> Timestamp {
        "2026-01-01T00:10:00Z".parse().unwrap()
    }

    fn ago(secs: i64) -> Timestamp {
        now().checked_sub(SignedDuration::from_secs(secs)).unwrap()
    }

    const GOLDEN: &str = "\
# HELP orch_outbox_rows Open outbox rows by state.
# TYPE orch_outbox_rows gauge
orch_outbox_rows{state=\"due\"} 3
orch_outbox_rows{state=\"waiting\"} 2
orch_outbox_rows{state=\"leased\"} 1
# HELP orch_outbox_oldest_due_age_seconds Age of the oldest due outbox row, 0 when none.
# TYPE orch_outbox_oldest_due_age_seconds gauge
orch_outbox_oldest_due_age_seconds 42
";

    #[test]
    fn renders_the_golden_text() {
        let stats = OutboxStats {
            due: 3,
            waiting: 2,
            leased: 1,
            oldest_due_at: Some(ago(42)),
        };
        assert_eq!(render(&stats, now()), GOLDEN);
    }

    #[test]
    fn an_empty_outbox_is_all_zeros() {
        let text = render(&OutboxStats::default(), now());
        assert_eq!(
            text,
            GOLDEN
                .replace("} 3", "} 0")
                .replace("} 2", "} 0")
                .replace("} 1", "} 0")
                .replace("seconds 42", "seconds 0")
        );
    }

    #[test]
    fn the_age_is_whole_seconds_and_never_negative() {
        let age_of = |oldest_due_at| {
            let stats = OutboxStats {
                due: 1,
                oldest_due_at: Some(oldest_due_at),
                ..OutboxStats::default()
            };
            render(&stats, now())
                .lines()
                .last()
                .unwrap()
                .rsplit(' ')
                .next()
                .unwrap()
                .to_owned()
        };
        assert_eq!(age_of(ago(0)), "0");
        assert_eq!(
            age_of(
                ago(90)
                    .checked_sub(SignedDuration::from_millis(900))
                    .unwrap()
            ),
            "90",
            "fractions of a second are dropped"
        );
        // The clock read behind the row's due time (skew between replicas): clamp to zero.
        assert_eq!(age_of(ago(-5)), "0");
    }

    #[test]
    fn the_load_gauges_are_written_without_a_label() {
        let text = render_load(&LoadStats {
            slots_in_use: 5,
            slots_configured: 32,
            subscribers: 7,
        });
        assert!(text.contains("dispatcher_slots_in_use 5\n"), "{text}");
        assert!(text.contains("dispatcher_slots_configured 32\n"), "{text}");
        assert!(text.contains("sse_subscribers_open 7\n"), "{text}");
        assert!(
            !text.contains('{'),
            "no label, so none can name a person: {text}"
        );
        assert!(
            text.contains("# TYPE sse_subscribers_open gauge\n"),
            "{text}"
        );
        assert!(text.contains("aggregate with sum"), "{text}");
    }

    #[test]
    fn the_pool_gauges_follow_the_readings_and_name_only_the_pool() {
        let text = render_pools(&[PoolReading {
            pool: "thread-store",
            max: 10,
            in_use: 4,
            idle: 2,
            waiting: 1,
        }]);
        assert!(
            text.contains("db_pool_connections{pool=\"thread-store\",state=\"in_use\"} 4\n"),
            "{text}"
        );
        assert!(
            text.contains("db_pool_connections{pool=\"thread-store\",state=\"idle\"} 2\n"),
            "{text}"
        );
        assert!(
            text.contains("db_pool_max_connections{pool=\"thread-store\"} 10\n"),
            "{text}"
        );
        assert!(
            text.contains("db_pool_waiting{pool=\"thread-store\"} 1\n"),
            "{text}"
        );
        assert_eq!(render_pools(&[]), "", "no pool registered, no sample");
    }

    #[test]
    fn the_history_counters_are_written_with_whole_microseconds() {
        let text = render_history(&HistoryStats {
            pages: 3,
            events_folded: 12_000,
            fold_micros: 2_500_007,
        });
        assert!(text.contains("history_pages_total 3\n"), "{text}");
        assert!(
            text.contains("history_events_folded_total 12000\n"),
            "{text}"
        );
        assert!(
            text.contains("history_fold_seconds_total 2.500007\n"),
            "{text}"
        );
        assert_eq!(text.matches("# TYPE").count(), 3);
    }

    #[test]
    fn the_deleting_counters_and_the_purge_gauge_are_written() {
        use orch_app::LateSource;
        let stats = DeleteStats {
            threads_deleted: 5,
            late_input_dropped: [(LateSource::Dispatcher, 2), (LateSource::Inbox, 1)],
        };
        assert_eq!(
            render_deleting(&stats, Some(3)),
            "\
# HELP threads_deleted_total Threads deleted by this process, the edits of a deleted thread included.
# TYPE threads_deleted_total counter
threads_deleted_total 5
# HELP late_input_dropped_total Results and rows held for a thread that was deleted meanwhile, dropped and never retried, by where.
# TYPE late_input_dropped_total counter
late_input_dropped_total{source=\"dispatcher\"} 2
late_input_dropped_total{source=\"inbox\"} 1
# HELP thread_purges_pending Deleted threads whose files are still to be erased.
# TYPE thread_purges_pending gauge
thread_purges_pending 3
"
        );
    }

    #[test]
    fn the_schedule_counters_list_every_reason_and_name_nobody() {
        use orch_core::{FiringRefusal, StoppedReason};
        let text = render_schedules(&orch_app::ScheduleStats {
            stopped: StoppedReason::ALL.map(|r| (r, r.index() as u64)),
            held: FiringRefusal::ALL.map(|r| (r, 10 + r.index() as u64)),
            fired: 7,
        });
        assert_eq!(
            text,
            "# HELP schedules_stopped_total Schedules this process stopped, by why (a reason of authority).\n\
             # TYPE schedules_stopped_total counter\n\
             schedules_stopped_total{reason=\"key_gone\"} 0\n\
             schedules_stopped_total{reason=\"key_expired\"} 1\n\
             schedules_stopped_total{reason=\"permission_lost\"} 2\n\
             schedules_stopped_total{reason=\"person_erased\"} 3\n\
             schedules_stopped_total{reason=\"missed\"} 4\n\
             # HELP schedules_held_total Firings of schedules held or refused for a reason of the moment, by why. The schedule stays active.\n\
             # TYPE schedules_held_total counter\n\
             schedules_held_total{reason=\"blocked\"} 10\n\
             schedules_held_total{reason=\"roles_stale\"} 11\n\
             schedules_held_total{reason=\"allowance\"} 12\n\
             schedules_held_total{reason=\"agent_unavailable\"} 13\n\
             schedules_held_total{reason=\"other\"} 14\n\
             # HELP schedules_fired_total Firings of schedules whose message was accepted by this process.\n\
             # TYPE schedules_fired_total counter\n\
             schedules_fired_total 7\n"
        );
    }

    #[test]
    fn the_api_key_counters_list_every_label_and_name_nobody() {
        use orch_ports::ApiKeyRolesMode;
        let text = render_api_keys(&orch_app::ApiKeyStats {
            created: [(ApiKeyRolesMode::Snapshot, 4), (ApiKeyRolesMode::Follow, 2)],
            revoked: 1,
            auth: [("ok", 9), ("invalid", 3), ("unavailable", 0)],
        });
        assert_eq!(
            text,
            "# HELP api_keys_created_total API keys made by this process, by roles mode.\n\
             # TYPE api_keys_created_total counter\n\
             api_keys_created_total{roles_mode=\"snapshot\"} 4\n\
             api_keys_created_total{roles_mode=\"follow\"} 2\n\
             # HELP api_keys_revoked_total API keys revoked by their maker through this process.\n\
             # TYPE api_keys_revoked_total counter\n\
             api_keys_revoked_total 1\n\
             # HELP api_key_auth_total API key bearers checked by this process, by result.\n\
             # TYPE api_key_auth_total counter\n\
             api_key_auth_total{result=\"ok\"} 9\n\
             api_key_auth_total{result=\"invalid\"} 3\n\
             api_key_auth_total{result=\"unavailable\"} 0\n"
        );
    }

    #[test]
    fn the_erased_accounts_are_counted_and_name_nobody() {
        assert_eq!(
            render_accounts(3),
            "# HELP accounts_erased_total Accounts erased by this process (ADR 0098).\n\
             # TYPE accounts_erased_total counter\n\
             accounts_erased_total 3\n"
        );
    }

    #[test]
    fn a_store_that_cannot_count_the_purges_leaves_only_the_gauge_out() {
        use orch_app::LateSource;
        let stats = DeleteStats {
            threads_deleted: 5,
            late_input_dropped: [(LateSource::Dispatcher, 2), (LateSource::Inbox, 1)],
        };
        let text = render_deleting(&stats, None);
        assert!(text.contains("threads_deleted_total 5\n"));
        assert!(text.contains("late_input_dropped_total{source=\"dispatcher\"} 2\n"));
        assert!(text.contains("late_input_dropped_total{source=\"inbox\"} 1\n"));
        assert!(!text.contains("thread_purges_pending"));
    }

    #[test]
    fn the_sharing_counters_are_written_by_action_and_visibility() {
        use orch_app::ShareAction;
        let stats = SharingStats {
            changes: ShareAction::ALL.map(|a| {
                let n = match a {
                    ShareAction::Share => 4,
                    ShareAction::Widen => 3,
                    ShareAction::Narrow => 2,
                    ShareAction::Rotate => 1,
                    ShareAction::Revoke => 5,
                };
                (a, n)
            }),
            reads_internal: 7,
            reads_public: 9,
        };
        assert_eq!(
            render_sharing(&stats),
            "\
# HELP share_changes_total Changes of a thread's share by its owner, by action.
# TYPE share_changes_total counter
share_changes_total{action=\"share\"} 4
share_changes_total{action=\"widen\"} 3
share_changes_total{action=\"narrow\"} 2
share_changes_total{action=\"rotate\"} 1
share_changes_total{action=\"revoke\"} 5
# HELP shared_reads_total Times a shared thread was opened through its link, by the visibility it was served at.
# TYPE shared_reads_total counter
shared_reads_total{visibility=\"internal\"} 7
shared_reads_total{visibility=\"public\"} 9
"
        );
    }

    #[test]
    fn the_tier_counter_says_how_many_echoes_were_dropped() {
        assert_eq!(
            render_tier(&TierStats {
                echoes_dropped: 3,
                network_echoes_dropped: 2
            }),
            "# HELP access_tier_echoes_dropped_total Access tier echoes (access-tier/v1) that were not one of the four tiers.\n\
             # TYPE access_tier_echoes_dropped_total counter\n\
             access_tier_echoes_dropped_total 3\n\
             # HELP network_tier_echoes_dropped_total Network tier echoes (network-tier/v1) that were not one of the three tiers.\n\
             # TYPE network_tier_echoes_dropped_total counter\n\
             network_tier_echoes_dropped_total 2\n"
        );
    }

    #[test]
    fn the_usage_counter_says_each_reason() {
        let text = render_usage(&UsageStats {
            reports_dropped: [
                (orch_app::UsageDrop::Invalid, 4),
                (orch_app::UsageDrop::JobLimit, 0),
                (orch_app::UsageDrop::SandboxInvalid, 2),
            ],
            tasks_swept: 17,
        });
        assert_eq!(
            text,
            "# HELP usage_reports_dropped_total Token usage reports (usage/v1) that were not logged, or sandbox members left out of logged totals, by why.\n\
             # TYPE usage_reports_dropped_total counter\n\
             usage_reports_dropped_total{reason=\"invalid\"} 4\n\
             usage_reports_dropped_total{reason=\"job_limit\"} 0\n\
             usage_reports_dropped_total{reason=\"sandbox_invalid\"} 2\n\
             # HELP usage_tasks_swept_total Tasks of the usage ledger removed by this process's retention sweep (ADR 0065).\n\
             # TYPE usage_tasks_swept_total counter\n\
             usage_tasks_swept_total 17\n"
        );
    }

    #[test]
    fn an_unknown_count_of_cloud_agents_is_no_sample_and_a_known_one_has_no_label() {
        assert_eq!(render_cloud_agents(None), "");
        assert!(render_cloud_agents(Some(0)).ends_with("\ncloud_agents_without_row 0\n"));
        assert!(render_cloud_agents(Some(2)).ends_with("\ncloud_agents_without_row 2\n"));
    }

    #[test]
    fn the_retention_counter_has_the_class_label_alone() {
        let text = render_retention(&orch_app::RetentionStats {
            removed: orch_core::RetentionClass::ALL.map(|c| (c, c.index() as u64)),
        });
        assert_eq!(
            text,
            "# HELP retention_removed_total Rows, runs and objects removed by this process's retention sweeps, by class of data.\n\
             # TYPE retention_removed_total counter\n\
             retention_removed_total{class=\"threads\"} 0\n\
             retention_removed_total{class=\"inbox\"} 1\n\
             retention_removed_total{class=\"watches\"} 2\n\
             retention_removed_total{class=\"agent_journal\"} 3\n\
             retention_removed_total{class=\"files_by_age\"} 4\n\
             retention_removed_total{class=\"orphan_files\"} 5\n\
             retention_removed_total{class=\"answer_reports\"} 6\n\
             retention_removed_total{class=\"safety_stops\"} 7\n"
        );
    }

    #[test]
    fn the_client_counters_say_each_kind_and_unknown() {
        let labels = |n: [u64; 5]| {
            ["phone", "desktop", "web", "agent", "unknown"]
                .into_iter()
                .zip(n)
                .collect::<Vec<_>>()
        };
        let text = render_clients(&ClientStats {
            threads_created: labels([1, 2, 0, 0, 3]),
            user_messages: labels([4, 0, 5, 6, 7]),
        });
        assert_eq!(
            text,
            "# HELP threads_created_total Threads created by a person's request, a fork included, by the kind of client the edge stamped.\n\
             # TYPE threads_created_total counter\n\
             threads_created_total{client=\"phone\"} 1\n\
             threads_created_total{client=\"desktop\"} 2\n\
             threads_created_total{client=\"web\"} 0\n\
             threads_created_total{client=\"agent\"} 0\n\
             threads_created_total{client=\"unknown\"} 3\n\
             # HELP user_messages_total Messages of people logged, by the kind of client the edge stamped.\n\
             # TYPE user_messages_total counter\n\
             user_messages_total{client=\"phone\"} 4\n\
             user_messages_total{client=\"desktop\"} 0\n\
             user_messages_total{client=\"web\"} 5\n\
             user_messages_total{client=\"agent\"} 6\n\
             user_messages_total{client=\"unknown\"} 7\n"
        );
    }

    #[test]
    fn the_child_session_counter_says_each_reason() {
        let text = render_child_sessions(&ChildSessionStats {
            dropped: [
                (orch_app::ChildSessionDrop::Rejected, 4),
                (orch_app::ChildSessionDrop::Malformed, 0),
                (orch_app::ChildSessionDrop::LedgerFull, 1),
                (orch_app::ChildSessionDrop::ChildDeleted, 2),
                (orch_app::ChildSessionDrop::Refused, 3),
                (orch_app::ChildSessionDrop::ForeignContext, 5),
            ],
        });
        assert_eq!(
            text,
            "# HELP child_sessions_dropped_total News about child sessions (child-sessions/v1) that was not applied, by why.\n\
             # TYPE child_sessions_dropped_total counter\n\
             child_sessions_dropped_total{reason=\"rejected\"} 4\n\
             child_sessions_dropped_total{reason=\"malformed\"} 0\n\
             child_sessions_dropped_total{reason=\"ledger_full\"} 1\n\
             child_sessions_dropped_total{reason=\"child_deleted\"} 2\n\
             child_sessions_dropped_total{reason=\"refused\"} 3\n\
             child_sessions_dropped_total{reason=\"foreign_context\"} 5\n"
        );
    }
}
