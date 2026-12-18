# Retention (ADR 0094)

`retention` has one key per class of data.

| Key | Values |
|---|---|
| `threads.days` | 1 to 36500 |
| `agentJournalDays`, `inboxDays`, `orphanFilesDays`, `filesDays` | a `RetentionAge`: 1 to 36500 days or `forever` (`RetentionAge::Forever`); 90 when absent |
| `sweepIntervalSecs` | 1 to 86400, default 600 |
| `files` (`RetentionFiles`, R7) | `orchestrator` (default) or `bucket`: the bucket's lifecycle rule ages files out and the orchestrator runs no age sweep. Refused unless `artifacts.store` is `s3` |

An age that is neither is a shape error at the key and quotes nothing.

Rule errors:

- `inboxDays` below `INBOX_REDELIVERY_FLOOR_DAYS` (7) while `webhook-github`, `webhook-github-apps` or `webhook-generic` is mounted; the error names the senders.
- `orphanFilesDays` below `ORPHAN_FILES_FLOOR_DAYS` (7), the life of a presigned upload URL.

Swept since: `inboxDays` R2, `agentJournalDays` R4, `filesDays` R5, `orphanFilesDays` R6. Tests: `tests/retention.rs`.
