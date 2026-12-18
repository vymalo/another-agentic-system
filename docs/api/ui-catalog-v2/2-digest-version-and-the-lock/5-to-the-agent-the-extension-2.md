# A2A extension: UI catalog (v2): 2. Digest, version and the lock (9 of 15)

[All parts](../2-digest-version-and-the-lock.md)

- `metadata["a2uiRendererCapabilities"] = {"1.0": {"supportedCatalogIds": [...], "inlineCatalogs"?: [...]}}` on every
  message, where `supportedCatalogIds` ends with the basic catalog id
  `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`, the only basic id. `a2uiClientCapabilities` is never
  sent, and `a2uiRendererDataModel` is not sent: the web does not implement data-model sync;
- when the card **also** lists `ui-catalog/v2` and the thread has a catalog to deliver:
  - `metadata["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {"catalogId", "version", "digest", "inline"}`,
    where `inline` says whether this message carries the catalog;
  - our `catalogId` **first** in `supportedCatalogIds`, on every such message (not only the one that carries the catalog);
  - `inlineCatalogs: [<the v2 document>]` only when the delivery is inline **and** the agent accepts inline catalogs; if it
    does not, `inline` is `false` and the agent refetches;
- each URI the message activates is in the `A2A-Extensions` header and in `message.extensions`, as ADR 0013 does for A2UI.
