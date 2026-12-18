# Every key: leaf

The orchestrator's own signing leaf ([ADR 0126](../../../architecture/09-architecture-decisions.md), adam-rs ADR 0110) is a certificate of kind `orchestrator`. The process makes the key in memory at start and renews it at two thirds of each leaf's life with a new key. It never writes the key to a file or the environment, nothing logs it, and the process is undumpable (`PR_SET_DUMPABLE` 0 on Linux). **Absent is `none`**: nothing is signed and readiness depends on no leaf.

With a source, `GET /readyz` is `503` until the first leaf arrives and after the last one ended; `/healthz` does not change. The leaf signs each utility model call (`tasks`) on the compact signed wire. A task with no leaf sends nothing and the process warns at start. A key of another source is exit 78. There is no variable.
