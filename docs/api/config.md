# The orchestrator's configuration file

One YAML file, read once at startup, configures the orchestrator ([ADR 0034](../architecture/09-architecture-decisions.md): the file, secrets by reference, validation, migration). The loader builds every key marked in these pages; a **reserved** key belongs to a named PR and is refused (exit 78). The [JSON Schema](config.schema.json) is generated from the Rust types (crate [`orch-config`](../../orchestrator/crates/config/README.md), loader in [`bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#the-configuration-file)). Related ADRs: 0035 (`models`, `tasks`), 0032 (`artifacts`), 0033 (`auth`, roles, `server.environment`), 0024 (`toolServers`), 0046 (`secrets`). Start with [the rules](config/file.md) and [the example](config/file/example.md).

- [The file](config/file.md): rules, errors, variables, the example, `GET /api/config`, the local profile.
- [server](config/server.md), [listeners](config/listeners.md), [database](config/database.md).
- [agents](config/agents.md): agents, gate, leaf, models, tasks, `ui`, MCP, webhooks.
- [sign-in](config/sign-in.md), [roles](config/roles.md).
- [artifacts and secrets](config/artifacts-and-secrets.md), [data kept](config/data.md).
- [people](config/people.md), [account](config/account.md).
- [platform agents](config/platform.md), [tool servers](config/tools.md).
