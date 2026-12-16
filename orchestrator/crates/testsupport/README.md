# orch-testsupport

Test-only helpers shared by the adapter and end-to-end tests: an in-process
fake A2A agent, a test instance of the orchestrator over real HTTP, and small
HTTP/SSE clients. Nothing here ships (`publish = false`, not in the image).

## Where it sits

A dev-dependency of [`orch-agent-a2a`](../agent-a2a/README.md),
[`orch-e2e`](../e2e/README.md) and the
[`orchestrator`](../../bin/orchestrator/README.md) binary's tests. It depends on
[`orch-app`](../app/README.md), [`orch-api`](../api/README.md),
[`orch-surface-agui`](../surface-agui/README.md) (mounted by `TestInstance`, like the default `ORCH_SURFACES=agui`) and
[`orch-ports`](../ports/README.md), and on `a2a-server-lf` for the fake agent and on `rmcp` (its client) for the
`thread-tools` script, and for `FakeToolServer` on `rmcp` (its server side) and on the `testkit` feature of `orch-ports` (the journal's `SeenRequest`).
Its helpers panic on failure, by design.

## Features

None.

## Tests

It is exercised by every crate that uses it (`orch-agent-a2a`, `orch-e2e`, the
`orchestrator` smoke test). Its own test, `tests/fake_stop.rs`, pins that a stopped
`FakeAgent` does not answer on a keep-alive connection a client opened before the stop
(every accepted connection fails at its next read or write once the agent is stopped),
and `tests/dispatcher_leases.rs` pins that `fast_dispatcher()` has a lease no stall of a machine
outlasts and that `crashing_dispatcher()` differs from it in the lease alone.

## See also

[`orch-e2e`](../e2e/README.md), [`orch-agent-a2a`](../agent-a2a/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance

**Input modes.** `FakeAgentOptions::input_modes` sets the card's `defaultInputModes` (default `["text/plain"]`). The binary takes `file-refs` in `FAKE_AGENT_EXTENSIONS`.

**Schedules.** `FakeAgentOptions::schedules` (`FakeSchedules`) makes the fake agent play `schedules/v1` when its card lists it. Each schedule can fire once after a delay, as a task in `schedule/<id>@<due>`. The binary takes `schedules` in `FAKE_AGENT_EXTENSIONS` and `FAKE_AGENT_SCHEDULE_FIRE_SECS`. `FakeSchedules::pause` adds `pause: true` to the card's entry and plays the draft operations `pause` and `resume`. A paused schedule is listed with `paused: true` and does not fire.
