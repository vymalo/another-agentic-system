# orch-app

The orchestrator application: the thread service `App`, the durable outbox `Dispatcher` and the `InboxWorker` that applies timers and stored reports, written against the ports only. Design: [`docs/orchestrator.md`](../../../docs/orchestrator.md).

`App<P: Ports>` runs [`orch_core::transition`](../core/README.md) in an optimistic commit loop against a `ThreadStore`, between [`orch-ports`](../ports/README.md) and [`orch-api`](../api/README.md). `Dispatcher<P>` claims outbox rows and delegates them through `AgentClient`. `InboxWorker<P>` applies due timers and stored reports, and routes a GitHub App's event to its owner's Kombi (`App::route_github_event`: a mention or a label starts or steers the run for the issue; a review wakes the run whose gate watches the commit it reviews; what a person wrote reaches the agent as quoted data; see [the page](../../../docs/api/webhooks/github-apps.md)). It depends on traits only ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)); state lives in the store ([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)).

- [Logic that moved to other crates, and configuration](moved-out.md)
- [Retention](retention.md), [utility calls and small jobs](utility-calls.md)
- Parts: [message parts](message-parts.md), [surfaces and dispatch](message-parts-surfaces.md), [a person's files](person-files.md)
- [Artifacts and default servers](artifacts-defaults.md), [import](import.md), [stack headroom](stack-headroom.md)
- Schedules: [schedules](schedules.md), [credential](schedule-credential.md), [stopping](schedule-stopping.md), [following](schedule-following.md)
- [Person, push, gates and the rest](topics.md)
