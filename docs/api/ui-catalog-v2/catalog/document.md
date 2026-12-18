# 1. The document

`catalogId` is `https://agents.vymalo.com/a2ui/catalogs/chat`, stable: versions differ by `version` and `digest`. The document is exactly an A2UI v1.0 inline catalog with three members and nothing else:

```json
{"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0", "components": {"Text": {}, "Column": {}}}
```

(`components` is shortened; [catalog 9](catalog-9.md) holds them all.) The first three rules are new in v2; the [schema rules](component-rules.md) are v1's.

- **`protocolVersion` is required and exactly `"1.0"`.** A2UI v1.0 reads a catalog without it as v0.9, which a v1.0 runtime cannot use.
- **No other member at the root:** no `functions`, `theme`, `instructions`, `metadata`, `$defs`, `$schema`, `$id`, `title` or `description`. A document with one is refused until a later version adds it.
- **A component schema has no key starting with `@`, no top-level `anyOf` or `oneOf`, and no `allowedParents` or `allowedChildren`.** A2UI v1.0 reserves `@` and forbids a top-level `anyOf` or `oneOf`. No component is named `Surface`, which A2UI v1.0 reserves.
