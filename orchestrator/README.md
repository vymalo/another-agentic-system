# Orchestrator

A stateless Rust service that speaks AG-UI to people ([`docs/api/agui.md`](../docs/api/agui.md)) and delegates each thread to one configured A2A agent. Every thread is an event log in Postgres; the process keeps nothing, so a restart mid-task loses nothing. The chat API is a set of CrateStack procedures ([`schema/chat.cstack`](schema/chat.cstack), [`schema/public.cstack`](schema/public.cstack); [`orch-rpc`](crates/rpc/README.md), ADR 0125).

![A person, the orchestrator, Postgres and an A2A agent](overview/flow.svg)

Design: [`docs/orchestrator.md`](../docs/orchestrator.md). ADRs: [`docs/architecture/09-architecture-decisions.md`](../docs/architecture/09-architecture-decisions.md).

- [Behaviour worth knowing](overview/behaviour.md): identity, `thread_state`, inbox, durability.
- [A2A adapter](overview/a2a-adapter.md): protocol, live cards, errors, limits.
- [Errors](overview/errors.md): classes, HTTP statuses, exit codes.
- [MVP simplifications](overview/mvp-simplifications.md): what is fixed or missing.
- [Rolling update](overview/rolling-update.md): why `job_started` needs a stop or two steps.
