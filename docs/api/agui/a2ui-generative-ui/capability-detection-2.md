# AG-UI binding: A2UI (generative UI) (7 of 14)

[All parts](../a2ui-generative-ui.md)

- **The UI catalog** (ADR 0023, `ui-catalog/v2`) rides on A2UI and is its own extension, `ui-catalog/v2`: it is sent only when the card **also** lists
  `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2` (read for that very message). Then the message carries
  `metadata["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {catalogId, version, digest, inline}`, the A2UI
  `supportedCatalogIds` start with our `catalogId` in **every** such message (so a strict A2UI agent never thinks the screen lost the
  catalog), and the catalog is in `inlineCatalogs` only in the message that made it current, when the agent's A2UI entry says
  `acceptsInlineCatalogs: true` (`inline: true`); in every other message, `inline: false`: the agent has the catalog or asks for it
  again. A card without the URI gets exactly the message it got before.

- A surface is **relayed whether or not the card lists the extension**: activation is optional in
  A2UI and a part is recognised by its media type. An **action** goes to the agent that sent the surface
  whatever the card says now, always as A2UI v1.0, and only for a surface whose operations are `"1.0"`.
