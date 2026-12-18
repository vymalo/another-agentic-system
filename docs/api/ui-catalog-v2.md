# A2A extension: UI catalog (v2)

- **URI:** `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2`
- **Status:** ✅ built · built 2026-11-20 in the A2UI v1.0 cutover ([ADR 0075](../architecture/09-architecture-decisions.md)); [`ui-catalog-v1.md`](ui-catalog-v1.md) is retired and no longer detected
- **Replaces:** [`ui-catalog/v1`](ui-catalog-v1.md). A v1 reader cannot read this document, so this is a new URI, not an edit ([extensions](extensions.md)).
- **Decided in:** ADR 0075 (decision 5 and the owner's answers of 2026-11-19), which amends [ADR 0023](../architecture/09-architecture-decisions.md) and ADR 0013. The agent side is adam-rs [ADR 0056](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0056-a2ui-v1-0-only-a-hard-cutover.md).
- **Defined by:** the web (the catalog). **Carried by:** the orchestrator. **Used by:** agents that speak A2UI v1.0.

The same job as v1: an agent learns which components the screen can draw and answers and asks through them. The A2UI version under it changes to **A2UI v1.0 only**. Read in this order:

1. [Overview](ui-catalog-v2/overview.md): what changed, who does what, the handshake.
2. [The catalog](ui-catalog-v2/catalog.md): the document, catalog 9, its numbers and digest.
3. [Transport](ui-catalog-v2/transport.md): orchestrator, log, card, message, actions.
4. [The web, scope and what was verified](ui-catalog-v2/web.md).
