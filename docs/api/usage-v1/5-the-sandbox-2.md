# Usage: 5. The sandbox, part 2

Part 2 of [Usage: 5. The sandbox](5-the-sandbox.md).

| The totals object holds | It means |
|---|---|
| `"sandbox": {"environment": "kubernetes", "usage": [entry, ...]}` | The commands ran in a pod and were measured: one entry per shape of the pod. |
| `"sandbox": {"environment": "kubernetes", "usage": []}` | A pod was asked for and no command ran in it: a measured zero. |
| `"sandbox": {"environment": "local"}` or `{"environment": "devcontainer"}` | The commands ran in the agent's own container or a dev container. Nothing was measured. |
| no `sandbox` | The run asked for no environment. There is nothing to say. |

**No `usage` means not measured, and not measured is never zero.** A client shows no figure for it, never `0`. The presence of `usage` says "measured", not the environment word. No `sandbox` is not a zero either.

[The members](sandbox-members.md), [what is counted](sandbox-counting.md).
