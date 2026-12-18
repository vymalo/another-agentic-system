# The orchestrator's configuration file: sharing (10 of 14)

[All parts](../sharing.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.files` | `orchestrator` or `bucket`, `orchestrator`. Who removes the files of idle threads. `bucket` leaves it to the lifecycle rule of the bucket: no age sweep runs and `filesDays` is not used. It needs `artifacts.store: s3`, else the file is refused (exit 78). A process that runs workers reads the lifecycle configuration at start and **refuses to start** when it finds no enabled rule (exit 78) or when the bucket fails while it reads the rule (exit 69, so a restart may succeed); what the rule says is never checked. The credentials need `s3:GetLifecycleConfiguration`. The orphan sweep still runs | — | now (R7) |

The inbox sweep cuts at now less the age and removes only finished rows last changed before the cut. A redelivery whose row is still
there is a duplicate; one whose row has gone is a new message. That is why the age has a floor. The built-in floor is 7 days for both
senders. It is a deliberately safe bound. The redelivery window of GitHub is not verified yet, and the one of a CI system is its own.
A sweep logs one line with two counts when it removed anything, and no row, key or person.
