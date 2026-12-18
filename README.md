<h1 align="center">
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/hero-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/hero-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/hero-dark.svg">
  <img alt="another-agentic-system. Start a job from a chat. An agent works it, the system checks it, and a pull request comes back. 0 agents hosted, 57 orchestrator crates, Postgres as the only durable state, 3 protocols." src="docs/public/brand/hero-light.svg" width="100%">
</picture>
</h1>

A protocol-agnostic **orchestration layer** for multi-agent work. Start a job from a chat, over MCP or by webhook. An agent works it, the system checks it against real checks, and a pull request comes back. It hosts no agents; Postgres holds the only durable state.

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/arch-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/arch-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/arch-dark.svg">
  <img alt="Figure 1. Architecture. You and other systems reach the orchestrator through an edge proxy. Stateless orchestrator replicas hold surfaces, a pure core and workers. Behind them are Postgres, any A2A agent, tools over MCP and a model endpoint." src="docs/public/brand/arch-light.svg" width="100%">
</picture>

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/flow-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/flow-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/flow-dark.svg">
  <img alt="Figure 2. A job as built. You start a job in the chat. The chat calls runAgent. The orchestrator stores the thread, an event and an outbox row in one transaction, claims the row, and sends an A2A task to the agent. The agent sends updates. The system verifies the work, appends to the event log, and the chat shows the pull request." src="docs/public/brand/flow-light.svg" width="100%">
</picture>

Run it on your machine (Docker Compose v2, mocks):

```sh
docker compose --profile app up --build
open http://127.0.0.1:8080
```

- [Documentation site](https://vymalo.github.io/another-agentic-system/)
- [Run it locally](docs/getting-started.md)
- [Deploy to Kubernetes](docs/guides/deploy.md)
- [More: all short pages](docs/more.md)
- [`ROADMAP.md`](ROADMAP.md), [`CONTRIBUTING.md`](CONTRIBUTING.md), [`SECURITY.md`](SECURITY.md)

Apache-2.0 or MIT, at your option. See [licences](docs/more.md#licences).
