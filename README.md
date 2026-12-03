# another-agentic-system

<img src="web/public/brand/panda.svg" alt="A boring giant panda in three colours, the mark of another-agentic-system" width="96" height="96" align="right">

A protocol-agnostic **orchestration layer** for multi-agent work. You start a
job from a chat — or another system starts one over A2A, MCP or a webhook.
An agent works it (and may ask the other agents you mentioned), the system
verifies it against real checks, and a pull request comes back. You read the
chat surface. Planner-led parallel work and reviewer agents are post-MVP.

Documentation site: <https://vymalo.github.io/another-agentic-system/>

It hosts no agents. It drives anything that speaks A2A, uses tools over MCP,
reacts to webhooks, and can be driven the same way. Its processes are
stateless; the only durable state is the job ledger and event log (the chat)
in Postgres.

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

