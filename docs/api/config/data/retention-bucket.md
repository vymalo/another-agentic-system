# Every key: retention.files

| Key | Type, default |
|---|---|
| `retention.files` | `orchestrator` \| `bucket`, `orchestrator`. Who removes idle threads' files. `bucket` leaves it to the bucket's lifecycle rule: no age sweep runs and `filesDays` is unused. Needs `artifacts.store: s3` (else exit 78). A process that runs workers reads the lifecycle configuration at start and **refuses to start** with no enabled rule (exit 78) or when the bucket fails while it reads (exit 69, a restart may succeed); what the rule says is never checked. The credentials need `s3:GetLifecycleConfiguration`. The orphan sweep still runs |
