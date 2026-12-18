# A2A extension: signed turns (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/signed-turns/v1`
- **Status:** 🚧 planned · **proposed (2026-11-27), card ANR-996; nothing is built on either side.** The agent's half is decided ([adam-rs ADR 0068](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0068-adam-signs-its-own-history.md), accepted 2026-11-22, slice T4) and not built. This page and [ADR 0111](../architecture/09-architecture-decisions.md) are the orchestrator's side, proposed with no owner decision yet.
- **Defined by:** adam-rs writes the rows and signatures; this system writes what a client does with them. **Used by:** agents that sign their history (adam, when the deployment turns it on), and the orchestrator.
- **Not this:** the person's signed prompt ([ADR 0087](../architecture/09-architecture-decisions.md)), a run's certificate ([ADR 0101](../architecture/09-architecture-decisions.md)) or [`signed-tool-requests-v1.md`](signed-tool-requests-v1.md): other keys and `typ`s.

The agent signs each assistant message and tool result it commits. A client **compares** what it shows with those rows: a match is verified, anything else is marked unverified. [Purpose](signed-turns-v1/purpose.md).

More: [the flow](signed-turns-v1/flow.md), [the card](signed-turns-v1/card.md), [the rows](signed-turns-v1/rows.md), [what it asks of adam](signed-turns-v1/asks.md), [what the orchestrator checks, storage, security, conformance](signed-turns-v1/what-the-orchestrator-checks.md#what-the-orchestrator-checks).
