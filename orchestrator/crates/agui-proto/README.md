# orch-agui-proto

The AG-UI 1.0 wire protocol as Rust types, and nothing else: no orchestrator crate, no agent host, no AG-UI SDK. It is the vocabulary the AG-UI projection of the event log (`orch-agui-projection`, then `orch-surface-agui`) speaks, kept apart so it can be checked against the protocol's own schema. See [ADR 0004](../../../docs/architecture/09-architecture-decisions.md) (protocols are closed enums) and [ADR 0009](../../../docs/architecture/09-architecture-decisions.md).

- [What it holds](docs/holds.md)
- [Rules the types keep](docs/rules.md), [example](docs/example.md)
- [The vendored schema](docs/schema.md)
- [Tests](docs/tests.md)
