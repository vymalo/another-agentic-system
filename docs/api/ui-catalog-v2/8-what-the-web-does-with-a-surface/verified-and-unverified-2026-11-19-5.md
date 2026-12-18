# A2A extension: UI catalog (v2): 8. What the web does with a surface (10 of 11)

[All parts](../8-what-the-web-does-with-a-surface.md)

- **The A2A binding** (the extension specification, the same text as
  <https://a2ui.org/specification/v1.0-a2ui-extension-specification/>, read 2026-11-19): the URI
  `https://a2ui.org/a2a-extension/a2ui/v1.0`; the card's `params` are the inner `1.0` object; the capabilities are
  `message.metadata["a2uiRendererCapabilities"]`, scoped to the message's turn, and the rule quoted in
  [No capabilities, no surface](../2-digest-version-and-the-lock/5-to-the-agent-the-extension-4.md#no-capabilities-no-surface); a data part carries `metadata.mimeType =
  "application/a2ui+json"` and a `data` that MUST be an array of messages, processed in order, a failing message not
  stopping the rest; an action travels the same way.

- **Catalogs for 1.0 MUST declare `"protocolVersion": "1.0"`, and a v0.9 catalog cannot be used by a 1.0 runtime**; the `@`
  prefix is reserved; names follow UAX #31 (`specification/v1_0/docs/evolution_guide.md`). Every property name of
  catalog 9 is an ASCII letter followed by ASCII letters, digits or `_`, so it meets UAX #31.

- The specification is stable: "Breaking changes go into a future major version" (`specification/v1_0/README.md`).
