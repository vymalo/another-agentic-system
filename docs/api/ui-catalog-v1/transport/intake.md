# 3. From the web to the orchestrator

A run (`POST /agui/agents/{agentId}`, [run binding](../../agui/run-binding.md)) may carry the catalog in `forwardedProps["vymalo.uiCatalog"]`:

```json
{"vymalo.uiCatalog": {
  "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat",
  "version": 1,
  "digest": "sha256:<64 hex>",
  "catalog": {"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "components": {"Text": {}, "Column": {}}}
}}
```

**When the web sends it:** on a run that creates a thread. It also sends on a later run in three cases. The thread's `STATE_SNAPSHOT` has no `uiCatalog`. The web's `version` is higher. Or the versions are equal and the digests differ. An older UI sends nothing. The member is read on every run and applies only when the run applies an input.

**What the orchestrator checks before anything is written:**

| Rule | Refusal |
|---|---|
| The member is an object of that shape; `catalog.catalogId` equals `catalogId`; `catalogId` is an absolute https URL of at most 256 bytes; `version` is 1 to 1,000,000; `digest` matches `^sha256:[0-9a-f]{64}$` **and** equals the recomputed digest | 400, naming the rule |
| The serialised `catalog` is at most 64 KiB | 413 |
| At most 64 components; keys match `^[A-Z][A-Za-z0-9]{0,63}$`; nesting at most 32 deep; [the document's rules](../components/document.md) hold (no `$ref`, ASCII keys, integers only, no `functions` or `theme`) | 400, naming the rule |
| Each component schema compiles as JSON Schema 2020-12 (no remote resolution) and has `properties.component.const` equal to its key | 400, naming the component |
