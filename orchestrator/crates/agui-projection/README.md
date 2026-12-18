# orch-agui-projection

The AG-UI view of the event log, as pure functions: a fold from orchestrator events to AG-UI frames, and the translation of a `RunAgentInput` to core inputs. No `async`, no I/O, so the compiler enforces that the projection stays a function of the log. No features, no environment variables.

The normative mapping is [`docs/api/agui.md`](../../../docs/api/agui.md) ([ADR 0012](../../../docs/architecture/09-architecture-decisions.md)): the event log is the only source of truth ([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)) and AG-UI is a view of it. Protocols are closed enums ([ADR 0004](../../../docs/architecture/09-architecture-decisions.md)), so frames are the typed events of [`orch-agui-proto`](../agui-proto/README.md).

It depends on [`orch-core`](../core/README.md) (events and inputs) and `orch-agui-proto`, and on nothing else of the orchestrator. [`orch-surface-agui`](../surface-agui/README.md) feeds it events from `App::event_stream` and writes its frames as SSE.

- [Rules the fold keeps, and known limits](docs/rules.md)
- [Parts of a message](docs/parts.md)
- [Questions and tool approvals](docs/questions-approvals.md)
- [Team events](docs/team.md), [members](docs/team-members.md)
