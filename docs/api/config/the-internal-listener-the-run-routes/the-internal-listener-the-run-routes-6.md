# The orchestrator's configuration file: The internal listener (the run routes) (6 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

**What is not here:** today's caller authentication is one static token per caller (`SharedTokens`), not a TokenReview of the
service-account token or mTLS. The model keys are the deployment's configuration, not a vault. The routes are absent from
`orchestrator/schema/chat.cstack` on purpose. S9 brings the injector's own identity scheme, and the deployment of the vault. The chart's
`orchestrator.internal` values are what turn the section on ([`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-run-routes-adr-0084-cards-anr-378-and-anr-578)).

### The agents' listener

*Built 2026-12-03 (the owner's decision of 2026-12-03, [ADR 0122](../../../architecture/09-architecture-decisions.md)).* The
agents call the orchestrator for one thing: the thread tools (`/thread-tools/{threadId}/mcp`, the `thread-tools/v1`
extension), with the thread token the orchestrator gave them. `server.agentListener` serves them on **their own port**,
and nothing else is served there: no resource API, no AG-UI, no probe, no identity layer. `server.listen` then no longer
serves the thread tools.
