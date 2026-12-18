# orch-core

The pure core of the orchestrator: the contract types of the chat API, the job ledger, the verification gate, and `transition`, the one function that decides what happens next. No async, no I/O, no protocol dependencies. No features or environment (`regex` serves the redaction filter).

![core is the innermost crate: core, ports, app, api](docs/layers.svg)

The compiler keeps the core pure ([ADR 0001](../../../docs/architecture/09-architecture-decisions.md), [ADR 0004](../../../docs/architecture/09-architecture-decisions.md): protocols are closed enums). Design: [`docs/orchestrator.md`](../../../docs/orchestrator.md). Next: [`orch-ports`](../ports/README.md), [`orch-app`](../app/README.md).

`SignedPrompt { envelope, binding }` is the person's envelope with its binding, one value from intake to the agent's request. `Job::signed_prompt` keeps the latest message's one (an unsigned message clears it) for sends the orchestrator starts itself.

Additions are additive: serde skips empty members and reads leniently. A struct literal outside this workspace needs the new member (`None` or empty).

- [Message parts and input modes](docs/parts.md)
- [Edge client and usage](docs/usage.md), [small jobs and identity](docs/identity-small-jobs.md)
- [Schedules](docs/schedules.md), [cloud agents](docs/cloud-agents.md)
- [Questions](docs/questions-approvals.md), [tool approvals](docs/approvals.md)
- Teams: [events](docs/team-events.md), [writer](docs/team-writer.md), [routing and checkpoints](docs/team-routing.md), [the team push](docs/team-push.md)
- [Import](import.md)
