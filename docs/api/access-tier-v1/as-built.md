# Access tier: as built

Part of [access tier (v1)](../access-tier-v1.md).

Proved on mocks only: no live model, real GitHub or adam-rs build.

| Place | As built |
|---|---|
| Decision | `App::resolve_tier` (`crates/app/src/tier.rs`); own messages through `crates/app/src/app/messages.rs`, `crates/core/src/verify.rs`, `transition.rs` |
| Job | `Job.tier` is the person's newest tier; a redelivery, a refused cancel and an action set it too |
| Stop and send | Each message logs its own tier; the next job starts with the newest given one |
| Send | Dispatcher read, then the adapter's read (`Unsupported` fails the job). An in-process agent lists no tier |
| Echo | The first non-`submitted` status and any change carry `agent_status.data.tier`; a poll reads it from the task. An echo outside the four words is dropped and counted (`access_tier_echoes_dropped_total`) |
| Edit and fork | `ForkAt::Replace` and `FirstMessage` carry `tier` |
| Surfaces | `GET /api/me`, the capabilities key, the web chip and badge ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#access-tier)), the mock agent `mock-tiered` ([`dev/README.md`](../../../dev/README.md)) |

Touched: the `AccessTier` enum, [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json).
