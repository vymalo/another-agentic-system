# A2A extension: UI catalog (v2): 2. Digest, version and the lock (10 of 15)

[All parts](../2-digest-version-and-the-lock.md)

```json
{"message": {
  "parts": [{"text": "Which database?"}],
  "extensions": ["https://a2ui.org/a2a-extension/a2ui/v1.0", "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"],
  "metadata": {
    "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2": {
      "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "version": 9,
      "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2", "inline": true},
    "a2uiRendererCapabilities": {"1.0": {
      "supportedCatalogIds": ["https://agents.vymalo.com/a2ui/catalogs/chat",
                              "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"],
      "inlineCatalogs": [{"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0", "components": {"Text": {}}}]}}}}}
```

(`components` is shortened here; the real entry is the whole document.) The `a2uiRendererCapabilities` object, with
catalog 9 inline, validates against A2UI's `renderer_capabilities.json` (*verified 2026-11-19*, as above).

A card without the `ui-catalog/v2` URI gets the basic capabilities only. A card without the A2UI v1.0 URI gets no A2UI
capabilities at all.
