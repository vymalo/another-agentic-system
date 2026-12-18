# The orchestrator's configuration file: sharing (6 of 14)

[All parts](../sharing.md)

The other keys are the classes of [ADR 0094](../../../architecture/09-architecture-decisions.md), one key each. The owner decided on
2026-11-24 that every class has an open-source default of 90 days. An age is a whole number of days from 1 to 36500. The word
`forever` keeps a class for ever, and nothing else does. `0`, a negative number, a decimal, a quoted number and any other word are
refused at startup (exit 78), naming the key and quoting nothing. A deployment that sets nothing loses its finished inbox rows after 90
days, where today they are kept for ever.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.threads.days` | 1 to 36500, `90`. Days a thread is kept after its last event. A sweep runs once at start and then every `retention.sweepIntervalSecs`, in every process that runs workers (`all` and `worker`), reads 100 threads at a time oldest first and logs one line with the count when it erased any (no person, no thread). Several replicas may run it | — | now |
