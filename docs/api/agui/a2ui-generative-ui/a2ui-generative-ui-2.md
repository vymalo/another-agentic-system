# AG-UI binding: A2UI (generative UI) (2 of 14)

[All parts](../a2ui-generative-ui.md)

**This section describes what is built: A2UI v1.0, and nothing older.** The hard cutover
([ADR 0075](../../../architecture/09-architecture-decisions.md), built 2026-11-20) has its contract in
[`ui-catalog-v2.md`](../../ui-catalog-v2.md): the card entry `https://a2ui.org/a2a-extension/a2ui/v1.0`,
`a2uiRendererCapabilities` keyed `"1.0"`, no surface in a turn without them, and actions with five members only
([section 5](../../ui-catalog-v2/2-digest-version-and-the-lock/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)). A `v0.9.1` agent — the release this system spoke before
the cutover — is a card that speaks no A2UI to this build: it is sent no capabilities and draws nothing.
