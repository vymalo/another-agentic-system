# A2A extension: UI catalog (v2): 8. What the web does with a surface (9 of 11)

[All parts](../8-what-the-web-does-with-a-surface.md)

- **A catalog** is `{catalogId}` required, with optional `protocolVersion` (default `"0.9"`), `components`, `functions`,
  `$defs`, `$schema`, `$id`, `title`, `description`, `metadata` and `instructions`, and nothing else. A component may not
  be named `Surface`, and its definition may carry `allowedParents`, `allowedChildren` and `metadata`, and no top-level
  `anyOf` or `oneOf` (`catalog_definition.json`).

- **Capabilities.** The renderer's are `{"1.0": {supportedCatalogIds (required), inlineCatalogs?}}`, each inline catalog
  a catalog definition (`renderer_capabilities.json`); the agent's are `{"1.0": {supportedCatalogIds?,
  acceptsInlineCatalogs? (default false)}}` (`agent_capabilities.json`).

- **The basic catalog** has `"catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"` and
  `"protocolVersion": "1.0"` (`catalogs/basic/v1/catalog.json`). The id is not a resolvable URL: a fetch of that path
  in the repository answers 404, as the schema says an id need not resolve.
