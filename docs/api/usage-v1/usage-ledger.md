# Usage: the ledger of the people

Part of [usage (v1)](../usage-v1.md).

The `model_usage` and `model_usage_total` events are folded into the usage ledger of the people ([ADR 0065](../../architecture/09-architecture-decisions.md)), in the transaction that logs them.

- The ledger keeps one row per task, in the UTC month and day of the latest event that changed it. The row outlives the thread.
- A total replaces the task's counts and its `sandbox` whole (section 4). It is never added to the calls or an earlier total. A call adds only while the task has no total.

A person reads their month at `GET /api/me/usage?month=YYYY-MM` ([`getMyUsage`](../../../orchestrator/schema/chat.cstack)), priced with the deployment's table (`usage.prices`, [`config.md`](../config/sharing/usage.md#usage)). The answer holds tokens per provider and model, and sandbox time per shape with the price of each line. A total says whether the answer is complete. A sandbox that was not measured (`local`, `devcontainer`) is never priced and makes the total incomplete. Prices are in neither the ledger nor this contract.

Continues in [part 2](usage-ledger-2.md).
