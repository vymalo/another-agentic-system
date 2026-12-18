# SQLSTATEs: `sqlstate`

What a server's error says to do: one table for both PostgreSQL adapters (`orch-store-postgres` and `orch-secrets-pg` each build their port's error from it; ADR 0107 decision 5).

| `sqlstate::class(code)` | Codes |
|---|---|
| `Transient` | classes `08` and `53`, `40001`, `40P01`, `57P01` to `57P03` |
| `Corrupt` | `OR001` (`RuleCode::Corrupt`): stored data breaks an invariant a schema function checks |
| `Internal` | `OR002` (`RuleCode::BadArguments`, a caller's bug); an unknown `OR` code; every other code |

`RuleCode` is a closed enum of the class `OR`, the orchestrator's own (adam-rs raises `AD`, the platform `AP`; PostgreSQL 18 uses none, verified 2026-11-27). `sqlstate::is_retried_at_connect` is the two codes a pool retries at connect, as sqlx did: `53300`, `57P03`. A lock timeout (`55P03`) and a unique violation are each adapter's to read.
