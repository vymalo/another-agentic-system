# A2A extension: UI catalog (v2): 2. Digest, version and the lock (12 of 15)

[All parts](../2-digest-version-and-the-lock.md)

For an adam agent this means `ask_user`, `show` and the plan tools draw a surface only when the message that started or
resumed the run carried `a2uiRendererCapabilities["1.0"]` and the surface's `catalogId` is among its `supportedCatalogIds`
or its `inlineCatalogs`; otherwise they answer in words (adam-rs ADR 0056, decision 5). A catalog the agent holds from an
earlier message or from `get_ui_catalog` does not offer a surface by itself.

The orchestrator still relays any surface it receives (activation is optional in A2UI; a part is recognised by its media
type), so this rule is the agent's.

### Actions

A person's gesture goes back to the agent as an A2UI v1.0 action, in a data part of media type `application/a2ui+json`
(on the part and in `metadata.mimeType`), on the same A2A task:

```json
{"data": [{"version": "1.0", "action": {
  "name": "answer",
  "surfaceId": "s1",
  "sourceComponentId": "db-form",
  "timestamp": "2026-11-19T10:00:00Z",
  "context": {"answers": [{"id": "db", "values": ["pg"]}]}}}],
 "kind": "data",
 "metadata": {"mimeType": "application/a2ui+json"}}
```
