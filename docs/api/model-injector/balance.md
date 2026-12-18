# The injector's balance read

Part of [the model-credential injector](../model-injector.md).

At every model call the injector reads the ledger: `GET <injector.budget.url>/budget/v1/remaining?account_id=<accountId>`, in the ledger's micro-USD, behind the shared secret in `injector.budget.tokenProperty`. It runs after the lease lookup, since it needs the account the lease named.

**A read, never a debit.** The injector books nothing and moves no money: the ledger is the source of truth and the injector can only refuse. A call let through is settled later by the ledger.

**Caching.** The answer is cached per account for `injector.budget.cacheTtlSecs` (default 10 s, allowed 1 to 30). A stale balance lets a person overspend by what they spend inside the TTL until settlement books it. Ten seconds bounds that to a few calls and cuts ledger reads tenfold. Above 30 s is refused.

**Unknown account.** The ledger answers `200` with `0` (its own rule), not a 404. Zero credit fails closed, with the same refusal as a person who spent everything: one "you cannot spend" to document and handle.

**Ledger unavailable** (`503 budget_unavailable`, a timeout, a wrong secret). The metadata stays unset and `authorization.budget-readable` refuses with `403`. An outage is not the person's spending, so it is not reported as such. It is never a zero and never a pass.

**Signed and unclamped.** `remaining_micros` of 0 or less (an overshoot) means nothing left.
