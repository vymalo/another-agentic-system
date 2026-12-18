# The orchestrator's configuration file: sharing (9 of 14)

[All parts](../sharing.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.orphanFilesDays` | 7 to 36500 or `forever`, `90`. Days an object that no artifact names is kept. Below 7 the file is refused, because a presigned upload URL can live seven days. The age is the store's own time of the object: the last time it was written, uploaded or copied. An object younger than the age is never touched. An object counts as named when an `artifact` event or a message part of its thread's log carries its hash; the log decides, never the store. The objects of a thread that does not exist go, and those of a thread with a running job stay. The sweep runs in `all` and `worker` when an artifact store is configured, lists 500 objects at a time, and logs one line with one count when it removed any (no person, no thread, no file). A store that cannot list, or a failure, is a warning, and the next pass tries again | — | now (R6) |
