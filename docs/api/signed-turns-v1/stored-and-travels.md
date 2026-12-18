# Signed turns: what is stored and what travels

Part of [signed turns (v1)](../signed-turns-v1.md).

| | Rows |
|---|---|
| Beside the log | The rows as received, verbatim as text (not re-serialised), with the `kid` and the time of the check, in the commit of the agent message. It is durable state beside the log, not in it (the amendment of invariant 3). A row that passed is not checked again against a later card. |
| A frame, the search index, a notification, a model prompt, the orchestrator's own model calls | Never. The `signed` mark is the one thing a frame carries. |
| An erase of the thread or account | Erases them. |
| A fork | Copies none. Its rows come from its own tasks. The fork's first message sends one run's rows of the source thread back ([the fork](fork.md)). |
| An export | Carries them with the public keys (by `kid`) that verified them, so a third party can check the file without the orchestrator. |
| A shared thread's link | Carries none. |

Not checked until T4: whether a task's message carries the whole re-signed transcript. If so, only the latest run's rows are kept per thread, and a fork cuts that run. Otherwise each run's rows are kept.
