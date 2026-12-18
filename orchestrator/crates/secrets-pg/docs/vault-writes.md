# Vault writes and purge

A write takes `pg_advisory_xact_lock(vault_advisory_lock_key(owner, name))`, numbers the next version `max(high_water_version, max(version)) + 1` (`vault_names`, `0003_vault_names.sql`, one row per `(owner, name)` written in the same transaction, so a version is never reissued even if every row is gone), marks the current row superseded and inserts the new one, in one `READ COMMITTED` transaction with a bounded lock wait (`LOCK_TIMEOUT`).

`purge` is one `DELETE` of superseded rows at or before `now - SUPERSEDED_GRACE`. A read compares the same instant, so a version past its grace is refused even before its row goes.
