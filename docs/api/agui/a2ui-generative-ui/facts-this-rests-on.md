# AG-UI binding: A2UI (generative UI) (3 of 14)

[All parts](../a2ui-generative-ui.md)

### Facts this rests on

*Verified 2026-11-19* from `a2ui-project/a2ui` at `b4f91c26fcf62abc0720c21a65840220941d0a3f`
(`specification/v1_0/json/*.json`, `catalogs/basic/v1/catalog.json`) and
<https://a2ui.org/specification/v1.0-a2ui-extension-specification/>, unless it says otherwise. The
[assistant-ui A2UI page](https://www.assistant-ui.com/docs/tools/a2ui.md) and the npm package
`@ag-ui/a2ui-middleware` 0.0.10 (its `dist/index.d.ts` and `dist/index.js`, read from the registry tarball)
were the AG-UI side of it on 2026-09-29.

| Claim | A2UI v1.0 |
|---|---|
| Media type of a part that carries A2UI | `application/a2ui+json`, on the part (`mediaType`) and in `DataPart.metadata["mimeType"]` |
| The part's `data` | "MUST be an array of messages", processed in order, a failing message not stopping the rest |
| A2A extension URI | `https://a2ui.org/a2a-extension/a2ui/v1.0` |
| Advertising it in the card, activating it | both optional ("encouraged" for the card); activation is by the `A2A-Extensions` header (the spec's examples write `X-A2A-Extensions`, and both are sent) |
| What the client sends with a message | `message.metadata["a2uiRendererCapabilities"] = {"1.0": {"supportedCatalogIds": [...], "inlineCatalogs"?}}`, scoped to that message's turn |
