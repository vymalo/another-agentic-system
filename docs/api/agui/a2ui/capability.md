# A2UI capability detection

ADR 0008: the live card is read for every message and capabilities request, never cached, fail closed.

![From the card to the surface and the action](a2ui-flow.svg)

- The card **lists** A2UI when `capabilities.extensions` has an entry whose `uri` is exactly `https://a2ui.org/a2a-extension/a2ui/v1.0`. Any other URI (`…/a2ui/v0.9.1` above all), scheme, trailing slash or case is not A2UI.
- **Listed:** the message carries `a2uiRendererCapabilities` keyed `"1.0"` with the basic catalog the web renders. The URI goes into `A2A-Extensions` and `message.extensions`, and the capabilities document declares `custom[<uri>]`.
- **Not listed** (or unreadable): nothing A2UI-specific is sent or declared.
- **The UI catalog** (ADR 0023, `ui-catalog/v2`) rides on A2UI and is its own extension: sent only when the card **also** lists `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2` ; the message then carries `metadata["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {catalogId, version, digest, inline}`. The A2UI `supportedCatalogIds` start with our `catalogId` in **every** such message, so a strict agent never thinks the screen lost it. The catalog is in `inlineCatalogs` only in the message that made it current, when the agent's A2UI entry says `acceptsInlineCatalogs: true` (`inline: true`); otherwise `inline: false`.
- A surface is **relayed whether or not the card lists the extension**: activation is optional and a part is recognised by its media type. An **action** goes to the agent that sent the surface whatever the card says now, always as v1.0, and only for a surface whose operations are `"1.0"`.
