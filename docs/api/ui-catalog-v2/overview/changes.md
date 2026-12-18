# What changed from v1

Everything not listed is v1's, unchanged in meaning. That covers the components, forms and answers, the ledger, the refetch, the forms catalog of an ask, and the web's rules on a surface.

| What | v1 | v2 |
|---|---|---|
| Extension URI | `…/ui-catalog/v1` | `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2` |
| The document | `{catalogId, components}` | `{catalogId, protocolVersion, components}`, `protocolVersion` exactly `"1.0"` |
| `catalogId` | `https://agents.vymalo.com/a2ui/catalogs/chat` | the same |
| Catalog `version` | 1 to 8 | **9** onwards |
| Digest | over the v1 document | over the v2 document, so every digest changes ([vector](../catalog/digest.md)) |
| The card's A2UI entry | `https://a2ui.org/a2a-extension/a2ui/v0.9.1` | `https://a2ui.org/a2a-extension/a2ui/v1.0` |
| Capabilities on a message | `a2uiClientCapabilities` keyed `"v0.9.1"` | `a2uiRendererCapabilities` keyed `"1.0"` |
| `version` of every A2UI message | `"v0.9.1"` | `"1.0"` |
| Basic catalog id | `…/v0_9_1/catalogs/basic/catalog.json` | `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json` |
| A turn without capabilities | no rule | the agent draws nothing ([no capabilities, no surface](../transport/actions.md)) |
| An action | `{version, action: {five members}}` | the same five members, `"version": "1.0"`, nothing else ([actions](../transport/actions.md)) |
| A surface of an earlier version | none | shown as made by an earlier version, its actions refused ([before the cutover](../web/before-the-cutover.md)) |
