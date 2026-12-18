# The orchestrator's configuration file: cloudAgents (2 of 8)

[All parts](../cloud-agents.md)

| Key | Meaning |
|---|---|
| `forms` | The platform's agent form of each kind a person may make. Only `folder` is accepted today; `coder` needs the GitHub App flow, which is not built. The orchestrator sets `name`, `owner`, `account`, `suspend`, `title`, `description`, `tags`, the model's `endpoint` and `model`, and the folder's `instructions.md`, so a form may not hold them. A form may hold a `model` mapping with the platform's other model settings, such as `auth: injector` (the platform refuses a keyless endpoint without it): the orchestrator merges the person's `endpoint` and `model` into it and keeps every other key. `agent.kind` must be the key's kind. **Leave `audience` out.** The orchestrator never sends one, so the platform lists a person's agent to administrators alone; its owner reaches it through the orchestrator's own procedures. The Helm chart refuses a form that sets it. **Every form carries `idleTimeout`** ([ADR 0132](../../../architecture/09-architecture-decisions.md)): a string of digits and `s`, `m` or `h` (`10m`), from `1m` to `24h`, the platform's own bounds for `spec.scaling.idleTimeout`. A form without it, or with another value, stops the process at start. The orchestrator passes it on unchanged, and a person's input never sets or removes it. |
