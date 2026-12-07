# orch-a2a-mapping

The pure mapping from A2A 1.0 values to the orchestrator's protocol-neutral
`AgentEnvelope`s and idempotency keys. No I/O, no async, no HTTP client: it
depends on the A2A value types (`a2a-lf`), `orch-core` and `orch-ports` only.

## Where it sits

A helper of the A2A adapter, split out so that the mapping (the part that
decides which idempotency key a status, artifact or message gets, and how
chunked artifacts are assembled) is a function of its inputs and can be
reused by any component that produces A2A values, not only the HTTP client.
Today [`orch-agent-a2a`](../agent-a2a/README.md) is its only user. Dependency
direction: `core` <- `ports` <- `a2a-mapping` <- `agent-a2a`
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md),
[ADR 0004](../../../docs/architecture/09-architecture-decisions.md)).

## Features and environment

No Cargo features; reads no environment variables.

## See also

[`orch-agent-a2a`](../agent-a2a/README.md),
[`orch-ports`](../ports/README.md), [`orch-core`](../core/README.md).

## Questions

The status message of an `input-required` task may hold a data part of `application/vnd.vymalo.questions+json`. It maps to
one `AgentUpdate::QuestionsAsked`, before the status, under `Task("a2a:<task>:status-msg:<message>:questions")`. A set
that does not parse or breaks a rule maps to nothing: the status's words are then the one `text` question.

A2A carries a data part as a protobuf `Struct`, whose numbers are doubles. So an agent's `"v": 1` can arrive as `1.0`:
adam-rs v0.25.0 sends it so (*verified 2026-12-07*). The mapping reads every whole double of the set as an integer
first, then checks the set. A number with a fraction stays as it is.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
