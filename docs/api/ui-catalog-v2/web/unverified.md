# What was not verified

*Unverified:*

- whether A2UI's SDKs read the `A2A-Extensions` header, besides the `X-A2A-Extensions` of the specification's examples (both it and `message.extensions` are sent; adam-rs reads the card and metadata, not the header);
- whether an A2A 1.0 agent puts the media type in `Part.mediaType` or `metadata.mimeType`: both are read and written, as in v1 ([A2UI in AG-UI](../../agui/a2ui-generative-ui.md));
- that the pinned `@assistant-ui/react-generative-ui` draws a lowered v1.0 surface: no release read `"1.0"` on 2026-11-19 (ADR 0075, decision 6), so the web lowers it and checks npm again.
