# A2A extension: UI catalog (v2): 8. What the web does with a surface (11 of 11)

[All parts](../8-what-the-web-does-with-a-surface.md)

- **Checked by running them:** catalog 9 against `catalog_definition.json`, the capabilities of [section 5](../2-digest-version-and-the-lock/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)
  with catalog 9 inline against `renderer_capabilities.json`, and the card's `params` against
  `agent_capabilities.json#/properties/1.0`, each with no error (Python `jsonschema` 4.26.0 with the schemas above in a
  local registry).

*Unverified:*

- whether A2UI's SDKs read the `A2A-Extensions` header the orchestrator sends, besides the `X-A2A-Extensions` of the
  specification's examples; both `message.extensions` and the header are sent, and adam-rs reads the card and the
  metadata, not the header;
- whether an A2A 1.0 agent puts the media type in `Part.mediaType` or in `metadata.mimeType`: both are read and both
  are written, as in v1 ([`agui.md`](../../agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui));
- that the pinned `@assistant-ui/react-generative-ui` draws a lowered v1.0 surface: no release read the released `"1.0"`
  on 2026-11-19 (ADR 0075, decision 6), so S2 lowers it and checks npm again.

The schemas are Apache-2.0 (the repository's `LICENSE`); nothing of them is copied into this page.
