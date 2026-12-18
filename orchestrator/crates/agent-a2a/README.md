# orch-agent-a2a

`AgentClient` over the A2A protocol (`a2a-client-lf`): live card and release-channels discovery, streaming delegation, resubscribe, polling and cancel.

An adapter of the `AgentClient` port in [`orch-ports`](../ports/README.md). An agent is an A2A agent-card URL and nothing else: no agent host, gateway or host SDK is a dependency ([ADR 0007](../../../docs/architecture/09-architecture-decisions.md)). Host conveniences are optional extensions, read live from the card, never cached, failing closed ([ADR 0008](../../../docs/architecture/09-architecture-decisions.md)). The release-channels extension is specified in `vymalo/another-agentic-platform` (`docs/extensions/release-channels-v1.md`). Only the [binary](../../bin/orchestrator/README.md) depends on it.

The pure mapping from A2A values to envelopes and idempotency keys is [`orch-a2a-mapping`](../a2a-mapping/README.md); this crate is the client around it (HTTP, streaming, resubscribe, errors, release channels, the thread-tools grant). It depends on [`orch-thread-token`](../thread-token/README.md) to mint the token.

- [Configuration and timeouts](docs/config.md)
- [The compact signed wire](docs/compact.md)
- [Signed prompt and identity](docs/signed.md)
- [Data parts and file ids](docs/parts.md)
- [Extensions: questions and schedules](docs/extensions.md)

See also [`orch-testsupport`](../testsupport/README.md), [`orch-e2e`](../e2e/README.md).
