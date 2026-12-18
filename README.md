<h1 align="center">
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/hero-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/hero-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/hero-dark.svg">
  <img alt="another-agentic-system. Start a job from a chat. An agent works it, the system checks it, and a pull request comes back. 0 agents hosted, 57 orchestrator crates, Postgres as the only durable state, 3 protocols." src="docs/public/brand/hero-light.svg" width="100%">
</picture>
</h1>

<img src="web/public/brand/panda.svg" alt="A boring giant panda in three colours, the mark of another-agentic-system" width="96" height="96" align="right">

A protocol-agnostic **orchestration layer** for multi-agent work. You start a
job from a chat — or another system starts one over MCP or a webhook (an A2A server is planned). An agent works it (and may ask the other agents you mentioned), the system
verifies it against real checks, and a pull request comes back. You read the
chat surface. Planner-led parallel work and reviewer agents are post-MVP.

Documentation site: <https://vymalo.github.io/another-agentic-system/>

It hosts no agents. It drives anything that speaks A2A, uses tools over MCP,
reacts to webhooks, and can be driven the same way. Its processes are
stateless; the only durable state is the job ledger and event log (the chat)
in Postgres.

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/strip-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/strip-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/strip-dark.svg">
  <img alt="another-agentic-system by the numbers: 2 client apps, 4 surface crates, 1 Helm chart, 2 licences to pick from." src="docs/public/brand/strip-light.svg" width="100%">
</picture>

<details>
<summary>How these numbers were counted</summary>

They are read from the repository, so they can drift. Count again with these commands.

- **0 agents hosted:** the system hosts none. It drives any A2A agent.
- **57 orchestrator crates:** `ls -d orchestrator/crates/*/ | wc -l`. The binary is in `orchestrator/bin/`.
- **Postgres:** the job ledger and the event log are the only durable state.
- **3 protocols:** A2A, MCP and AG-UI, as [Concepts](docs/concepts.md) and the context page list them.
- **2 client apps:** the chat surface in `web/` and the desktop app in `apps/tauri/`.
- **4 surface crates:** `ls orchestrator/crates | grep -c '^surface-'`.
- **1 Helm chart:** `deploy/chart`.
- **2 licences to pick from:** Apache-2.0 or MIT, as the end of this page says.

</details>

## Install

To run it on Kubernetes, use the Helm chart in [`deploy/chart`](deploy/chart/README.md).
[Deploy to a Kubernetes cluster](docs/guides/deploy.md) takes you from an empty namespace to a person signed in.

## Use it

To run the whole system on your machine with Docker Compose v2, on mocks:

```sh
docker compose --profile app up --build              # the whole system (first build takes minutes, the coder image is 2.9 GB); add -d --wait to return when healthy
open http://127.0.0.1:8080                           # the chat UI; the coder is preselected, "Mock coder" is one click away
```

Then follow [Run it locally](docs/getting-started.md). [`dev/README.md`](dev/README.md) describes the local stack.

## How it works

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/arch-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/arch-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/arch-dark.svg">
  <img alt="Figure 1. Architecture. You and other systems reach the orchestrator through an edge proxy. Stateless orchestrator replicas hold surfaces, a pure core and workers. Behind them are Postgres, any A2A agent, tools over MCP and a model endpoint." src="docs/public/brand/arch-light.svg" width="100%">
</picture>

*Fig. 1. Everything drawn is built. The orchestrator keeps nothing in memory that a restart would lose.*

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/flow-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/flow-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/flow-dark.svg">
  <img alt="Figure 2. A job as built. You start a job in the chat. The chat calls runAgent. The orchestrator stores the thread, an event and an outbox row in one transaction, claims the row, and sends an A2A task to the agent. The agent sends updates. The system verifies the work, appends to the event log, and the chat shows the pull request." src="docs/public/brand/flow-light.svg" width="100%">
</picture>

*Fig. 2. The steps as built today ([the runtime view](docs/architecture/06-runtime-view.md) draws the target design).*

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/public/brand/matrix-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/public/brand/matrix-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/brand/matrix-dark.svg">
  <img alt="Table 1. Protocols in and out. AG-UI chat is built both ways. A2A as a server is planned, as a client it is built. MCP, signed webhooks and timers are built as inputs. Outgoing webhooks are not built." src="docs/public/brand/matrix-light.svg" width="100%">
</picture>

*Table 1. From [the context and scope page](docs/architecture/03-context-and-scope.md#it-is-symmetric), which holds the status of each cell.*

- [Architecture](docs/architecture.md): the arc42 sections, from the context to the deployment.
- [How the orchestrator works](docs/orchestrator.md): ports and adapters around one pure function.
- [Concepts](docs/concepts.md): the words the documentation uses.
- [Architecture decisions](docs/architecture/09-architecture-decisions.md): the ADRs by number and title.
- [API index](docs/api/README.md): the contracts a client calls, and the A2A extensions.
- The parts: [the orchestrator workspace](orchestrator/README.md), [the chat surface](web/README.md),
  [the desktop app](apps/tauri/README.md) and [the Helm chart](deploy/chart/README.md).

## Contributing · Security · License

- [`ROADMAP.md`](ROADMAP.md): where the project is going, and what you can pick up.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): how to build, test and open a pull request.
- [`SECURITY.md`](SECURITY.md): how to report a vulnerability privately.

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Vendored agent skills keep their own
licenses; see [third-party-notices.md](third-party-notices.md).

