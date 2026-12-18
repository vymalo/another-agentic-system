# 5. To the agent: the message

To an agent whose card lists A2UI v1.0:

- `metadata["a2uiRendererCapabilities"] = {"1.0": {"supportedCatalogIds": [...], "inlineCatalogs"?: [...]}}` on every message; `supportedCatalogIds` ends with the basic id `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`, the only basic id. `a2uiClientCapabilities` is never sent; `a2uiRendererDataModel` is not sent (the web does not implement data-model sync).
- When the card **also** lists `ui-catalog/v2` and the thread has a catalog to deliver:
  - `metadata["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {"catalogId", "version", "digest", "inline"}`; `inline` says whether this message carries the catalog;
  - our `catalogId` **first** in `supportedCatalogIds`, on every such message;
  - `inlineCatalogs: [<the v2 document>]` only when the delivery is inline **and** the agent accepts inline catalogs; otherwise `inline` is `false` and the agent refetches.
- Each URI the message activates is in the `A2A-Extensions` header and in `message.extensions` (ADR 0013).
