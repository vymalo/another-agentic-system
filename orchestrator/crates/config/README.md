# orch-config

The orchestrator's configuration file: the typed keys, the JSON Schema generated from them, a three-pass validation that lists every error and never prints a value, and secrets by reference ([ADR 0034](../../../docs/architecture/09-architecture-decisions.md); every key is in [`docs/api/config.md`](../../../docs/api/config.md)).

**Pure**: it reads no file or environment variable and starts no thread. The binary reads them and passes them in, as text and through a `Resolve`. Configuration is the composition root's input, not a port ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)): it picks which compiled-in implementation each port gets, so it has no trait or testkit, and no implementation type appears in its public types.

It depends on `serde`, `serde_json`, `serde_norway` (the workspace's YAML parser), `schemars` and `jsonschema`, `secrecy`, `thiserror`, `url`, and on no other workspace crate. [`orchestrator`](../../bin/orchestrator/README.md) reads `ORCH_CONFIG_FILE`, lays the legacy environment variables over the tree and builds its own `Config`.

- [Errors carry no value; removed keys](docs/errors.md)
- [Secrets and the schema](docs/secrets-schema.md)
- [Retention](docs/retention.md)
- Sections: [account, chat, catalog](docs/sections.md), [cloud agents](docs/cloud-agents.md), [person](docs/person.md), [gates](docs/gates.md)
