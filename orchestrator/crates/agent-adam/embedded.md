# orch-agent-adam: the embedded build

The `AgentClient` an application links (feature `embedded`, ADR 0076 decision 5). Server build, features, tests: [README](README.md).

An application that embeds the orchestrator ([`orch-embed`](../embed/README.md)) hosts its agent with adam's engine (`adam-engine`, adam-rs ADR 0047) and gives the dispatcher this client. The engine is the application's. It builds it with its store, model client, turn keys, hooks and tools, starts it, and shuts it down after the orchestrator. The store is adam's SQLite store. This crate re-exports `adam_store_sqlite` and `adam_engine`.

- [Setup](embedded/setup.md), [builder methods](embedded/builder.md)
- [Mapping: engine events to envelopes](embedded/mapping.md)
- [Approvals](embedded/asks.md), [questions](embedded/questions.md)
- [Refusals and usage](embedded/limits.md), [live events](embedded/live.md)
- [Embedded tests](embedded/tests.md)
