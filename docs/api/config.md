# The orchestrator's configuration file

> **Status:** built. A key marked **reserved** belongs to a later change and is refused (exit 78, naming it) until it lands. Decided in [ADR 0034](../architecture/09-architecture-decisions.md) (the file, secrets by reference, validation), [0035](../architecture/09-architecture-decisions.md) (`models`, `tasks`), [0032](../architecture/09-architecture-decisions.md) (`artifacts`), [0033](../architecture/09-architecture-decisions.md) (`auth`, roles).

One YAML file, named by `ORCH_CONFIG_FILE` or `--config <path>`, read once at startup. It configures the orchestrator only. The web has no configuration and no secrets ([architecture](../architecture.md)); it reads the public `ui` subset from [`GET /api/config`](config/every-key-continued-3/get-apiconfig.md#get-apiconfig).

The loader is [`orch-config`](../../orchestrator/crates/config/README.md); the schema is [`config.schema.json`](config.schema.json). [Environment variables](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#environment) still work, over the file.

## Parts

- How it loads: [rules](config/rules.md), [secrets, URLs and prompts](config/references.md), [errors and the schema](config/errors-and-variables.md), [variables](config/variables.md).
- [an example](config/example.md), [the commands](config/commands.md), [the local profile](config/the-local-profile-profile-local.md).
- [Keys and sections](config/keys-and-sections.md): every key, each section, roles, the internal listener.
