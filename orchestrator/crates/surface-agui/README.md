# orch-surface-agui

The AG-UI interaction surface.

- `POST /agui/agents/{agentId}` takes an AG-UI 1.0 `RunAgentInput` and answers a stream of AG-UI events projected from the event log for the requester.
- `GET /agui/threads/{threadId}/connect` is the viewer's stream of a thread: replayed from the start or a `Last-Event-ID` cursor, then followed across runs. Its lifetime ends it, and the client reopens it from its last `id:` ([ADR 0082](../../../docs/architecture/09-architecture-decisions.md)). It reads `X-Vymalo-Device` ([`notifications-v1.md`](../../../docs/api/notifications-v1.md)) and holds that device's presence (`App::keep_present`); a foreign device or non-id is ignored. `connectThread` has no argument for the header yet, so `/rpc` does not reach this.
- `GET /agui/agents/{agentId}/capabilities` is the agent's `AgentCapabilities` document.

The binding, with mapping tables and refusals, is [`docs/api/agui.md`](../../../docs/api/agui.md) ([ADR 0012](../../../docs/architecture/09-architecture-decisions.md)).

- [Where it sits](docs/where.md)
- [Intake: signed prompt](docs/intake.md), [parts](docs/parts.md), [questions](docs/questions.md)
- [The projection cache](docs/cache.md)
