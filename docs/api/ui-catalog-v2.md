# A2A extension: UI catalog (v2)

- **URI:** `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2`
- **Status:** ✅ built · in the A2UI v1.0 cutover ([ADR 0075](../architecture/09-architecture-decisions.md), decision 9), as [`extensions.md`](extensions.md) says.
- **Replaces** [`ui-catalog/v1`](ui-catalog-v1.md), retired: a v1 reader cannot read this document, so this is a new URI.
- **Decided in:** [ADR 0075](../architecture/09-architecture-decisions.md) (decision 5), amending ADR 0023 and ADR 0013. The agent side is adam-rs ADR 0056.
- **Defined by:** the web (the catalog). **Carried by:** the orchestrator. **Used by:** agents that speak A2UI v1.0.

## Purpose

As in v1, an agent learns which components the screen can draw, answers and asks through them, and keeps working across UI versions. It uses only the A2A card, message metadata, A2UI's own capabilities and one MCP tool. What changes is the A2UI version under it: **A2UI v1.0 only**, no second dialect.

## More

- [Who does what](ui-catalog-v2/roles.md), [what changed from v1](ui-catalog-v2/changes.md), [the handshake](ui-catalog-v2/handshake.md)
- [The document](ui-catalog-v2/document.md), [schemas](ui-catalog-v2/schemas.md), [components](ui-catalog-v2/components.md), [catalog 9](ui-catalog-v2/catalog-9.md), [its numbers](ui-catalog-v2/numbers.md)
- [Digest, version, lock, log, agent, refetch, AG-UI (sections 2 to 7)](ui-catalog-v2/2-digest-version-and-the-lock.md)
- [What the web does with a surface, and verification (sections 8 and 9)](ui-catalog-v2/8-what-the-web-does-with-a-surface.md)
