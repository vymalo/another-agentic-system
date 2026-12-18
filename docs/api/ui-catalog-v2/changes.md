# UI catalog v2: what changed from v1

Everything else is v1's, unchanged in meaning.

| What | v1 | v2 |
|---|---|---|
| Extension URI | `…/ui-catalog/v1` | `…/ui-catalog/v2` |
| The document | `{catalogId, components}` | `{catalogId, protocolVersion, components}`, `protocolVersion` exactly `"1.0"` |
| `catalogId` | `https://agents.vymalo.com/a2ui/catalogs/chat` | the same |
| Catalog `version` | 1 to 8 | **9** onwards |
| Digest | over the v1 document | over the v2 document, so every digest changes ([new vector](2-digest-version-and-the-lock.md#2-digest-version-and-the-lock)) |
| A2UI entry of the card | `https://a2ui.org/a2a-extension/a2ui/v0.9.1` | `https://a2ui.org/a2a-extension/a2ui/v1.0` |
| Capabilities on a message | `a2uiClientCapabilities` keyed `"v0.9.1"` | `a2uiRendererCapabilities` keyed `"1.0"` |
| `version` of every A2UI message | `"v0.9.1"` | `"1.0"` |
| Basic catalog id | `…/v0_9_1/catalogs/basic/catalog.json` | `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json` |
| A turn without capabilities | no rule | the agent draws nothing |
| An action | `{version, action: {five members}}` | the same, `"version": "1.0"`, nothing else |
| A surface of an earlier version | none | shown as made by one, its actions refused ([section 9](8-what-the-web-does-with-a-surface.md#9-surfaces-from-before-the-cutover)) |

v1's examples and vectors say `"version": "v0.9.1"` and name the v0.9.1 basic catalog. Read them with `"1.0"` and the v1.0 id: nothing else changes.
