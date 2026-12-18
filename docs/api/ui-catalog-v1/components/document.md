# 1. The catalog: the document

`catalogId` is `https://agents.vymalo.com/a2ui/catalogs/chat`, stable: versions differ by `version` and `digest`. The document is exactly an A2UI inline catalog, `{"catalogId": …, "components": {…}}`, and nothing else (`functions` and `theme` are refused in v1). Rules:

- Every component schema is self-contained JSON Schema 2020-12: no `$ref`, `$dynamicRef`, `$id`, `$anchor` or `$schema`. Keys are ASCII. Numbers are integers (`maxLength: 120`, never `1.5`).
- Each schema validates the whole instance `{id, component, …}`: `properties.component.const` equals the component's key, and `additionalProperties` is `false`.
- Values are **literals**: no data bindings, no function calls.
- Every schema writes out `id` (a string of 1 to 256 characters) and `component` (the constant), and, **only in the schemas that list it**, `weight` (a number, A2UI's layout hint): it is in `Text`, `Column`, `Choices`, `Cards`, `Mermaid`, `Image` and `Stack` and in no other component, so a `Checklist`, a `Timeline`, a `Table`... refuse it as they refuse any member nobody has.
- A length counts **Unicode code points**, not UTF-16 units or bytes (`maxLength: 200` takes 200 emoji). The sizes of a surface (64 KiB, 400 components) are in [a surface sent again](../version-8/surface-again.md).

The whole catalog is one file, `web/src/features/chat/lib/a2ui/catalog/catalog.json`, with its version and digest in `catalog.lock.json` beside it. It reaches an agent in the message (`inlineCatalogs`) or by `get_ui_catalog`.
