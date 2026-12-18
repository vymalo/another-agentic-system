# orch-provisioner-platform

`AgentProvisioner` over the Platform API's owner routes. A person's first message to a coder agent makes their agent, a later one resumes it, and the call waits until it is `ready`.

An adapter of the `AgentProvisioner` port in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md), [ADR 0022](../../../docs/architecture/09-architecture-decisions.md)). The contract is the platform's OpenAPI document, `docs/api/platform-api-v1.openapi.json` in another-agentic-platform; nothing of that repository is a dependency ([ADR 0007](../../../docs/architecture/09-architecture-decisions.md)). The shared `chat` agent is never provisioned per person.

The binary builds it from the `provisioner:` section ([config](../../../docs/api/config/platform/provisioner.md); feature `provisioner-platform`, default on). Before a message to the agent called `coder`, `ensure_ready` makes or resumes the person's agent and waits ([`Provisioning`](../app/README.md)). The dispatcher then sends to the agent found in the registry under the name `ensure_ready` returns. The bound the application reports is `readyTimeoutSecs`.

- [Making an agent ready](docs/ensure-ready.md), with its states.
- [What it does](docs/behaviour.md): names, form, account, waiting.
- A person's own cloud agents: [create](docs/cloud-agents.md), [list and delete](docs/cloud-agents-list.md)
- [Configuration and credentials](docs/config.md), [certificate mode](docs/cert-mode.md)
- The platform's registry of GitHub Apps, read by hook (`GET /v1/github-apps/by-hook/{hook}`, the `GithubAppDirectory` port): the App webhook route finds an App through it ([ADR 0136](../../../docs/architecture/09-architecture-decisions.md), [`orch-github-apps`](../github-apps/README.md)).
- [Tests](docs/tests.md)
