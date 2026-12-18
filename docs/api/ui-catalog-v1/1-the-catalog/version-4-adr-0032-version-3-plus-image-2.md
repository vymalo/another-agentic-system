# A2A extension: UI catalog (v1): 1. The catalog (7 of 13)

[All parts](../1-the-catalog.md)

`Image` draws **a picture from a file of this thread**, named by the file's `sha256` (the `sha256` of the
[`vymalo.artifact`](../../agui/reasoning/reasoning-6.md#typed-artifacts) of a file an agent shared, which the artifact store kept:
[ADR 0032](../../../architecture/09-architecture-decisions.md), decision 11). It is **never a URL**: the
schema has no property that could carry one, and the web fetches nothing but its own route for the thread's files
(`GET /api/threads/{threadId}/artifacts/{sha256}`, [`getArtifact`](../../../../orchestrator/schema/chat.cstack)). `alt` is required, because the
person who cannot see the picture hears it. This replaces, for this catalog, the rule of
[ADR 0013](../../../architecture/09-architecture-decisions.md) that an image is a placeholder that is never fetched (the basic
catalog's `Image`, which names a URL, stays a placeholder).
