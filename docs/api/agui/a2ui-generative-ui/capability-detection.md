# AG-UI binding: A2UI (generative UI) (6 of 14)

[All parts](../a2ui-generative-ui.md)

### Capability detection

ADR 0008: read live, never cached, fail closed. The A2A adapter reads the live card for every call
that sends a message and for every capabilities request.

- The card **lists** A2UI when `capabilities.extensions` has an entry whose `uri` is exactly
  `https://a2ui.org/a2a-extension/a2ui/v1.0`. Any other URI — `…/a2ui/v0.9.1` above all — a different scheme,
  a trailing slash or another case is not A2UI (ADR 0075: one dialect, fail closed).

- **Listed:** the message carries `a2uiRendererCapabilities` keyed `"1.0"` with the basic catalog the web
  renders, the URI is added to `A2A-Extensions` and to `message.extensions` (with the release-channels URI when a
  release is selected), and the capabilities document declares `custom[<uri>] = {supportedCatalogIds}`.

- **Not listed** (or the card unreadable): nothing A2UI-specific is sent or declared. The next message
  after a card changes follows the new card.
