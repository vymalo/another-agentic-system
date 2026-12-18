# Usage: the client kind

The orchestrator writes `clientKind` on `model_usage` and `model_usage_total`. It is the kind of client of the message that started the job, as the edge stamped it ([ADR 0119](../../architecture/09-architecture-decisions.md)), never from the report. The usage ledger splits a person's month by it.
