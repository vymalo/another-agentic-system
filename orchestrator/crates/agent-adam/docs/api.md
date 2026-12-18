# API at a glance

| Item | What |
|---|---|
| `LocalAgents::memory(LocalOptions, &[LocalKind])` | the same over an in-memory journal: nothing survives the process |
| `migrate()` | creates the tables if missing; idempotent, safe from every replica (advisory lock of the prefix) |
| `client() -> LocalAgentClient` | the `AgentClient`; `LocalAgentClient::default()` hosts nothing |
| `run(CancellationToken)` | worker and notifier until cancelled; if one ends alone the other stops. With `steps: false` it only waits |
| `LocalKind` | closed set: `Echo` (repeats the message; no model). `ALL` |
| `LocalOptions` | `instance_id` (worker id in run leases: unique per process), `concurrency`, `lease_ttl`, `poll_interval`, `steps`. `new(id)`: 4, 30 s, 250 ms, `true` |
| `TABLE_PREFIX` | `"orch_agent_"`: tables `runs`, `journal`, `meta`, `push`, `blob`, `run_blob`, `body`; channels `events`, `signals`, all with the prefix |
| `LocalAgentsError` | keeps its source; `Classify` with the lower error's class; `unavailable(source)`. Holds no connection string and no driver `DETAIL`/`HINT` (they may quote a row): the chain ends in severity, message and SQLSTATE |

```rust
use orch_agent_adam::{LocalAgents, LocalKind, LocalOptions};
use tokio_util::sync::CancellationToken;

let agents = LocalAgents::connect(&database_url, None, LocalOptions::new("replica-1"), &[LocalKind::Echo]).await?;
agents.migrate().await?;
let client = agents.client();   // PortSet { agents: ByTransport { a2a, local: client }, .. }
let stop = CancellationToken::new();
tokio::spawn(async move { agents.run(stop).await });
```
