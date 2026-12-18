# What the A2UI v1.0 files say: catalogs and capabilities

- **A catalog** is `{catalogId}` required with optional `protocolVersion` (default `"0.9"`), `components`, `functions`, `$defs`, `$schema`, `$id`, `title`, `description`, `metadata`, `instructions`, and nothing else. A component may not be named `Surface`; its definition may carry `allowedParents`, `allowedChildren`, `metadata`, and no top-level `anyOf` or `oneOf`.
- **Capabilities.** The renderer's are `{"1.0": {supportedCatalogIds (required), inlineCatalogs?}}`, each inline catalog a catalog definition; the agent's are `{"1.0": {supportedCatalogIds?, acceptsInlineCatalogs? (default false)}}`.
- **The basic catalog** has `"catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"` and `"protocolVersion": "1.0"`. The id need not resolve (a fetch answers 404).
