# The capabilities document

`GET /agui/agents/{agentId}/capabilities` → `200 application/json`, an `AgentCapabilities` (validated against the vendored schema in tests), `Cache-Control: no-store`. The spec fixes the shape and leaves retrieval open. Errors: 401 without an identity, 404 for an `agentId` that is not listed, 503 when the registry cannot say whether it is (ADR 0022).

The card is read on every request and never cached (ADR 0008). A card that cannot be read in 3 s gives the smaller document (fail closed): identity with the name only, and no `custom`.

- `identity`: `name` is the display name from the configuration or the registry. `description` and `version` come from the live A2A card. They are absent when it has none or cannot be read.
- `transport{streaming:true, resumable:true}`: `resumable` speaks of the [connect stream](../connect/stream.md), a transport of our own (the spec: a consumer "MUST NOT expect either of the standard bindings to honour" it).
- `humanInTheLoop{supported:true, interrupts:true}`.
- `multiAgent{supported:true, delegation:true, subagents:[{name:<agentId>, description}]}`: the agent runs as a subagent of the run, and `name` is the `name` of its `SUBAGENT_STARTED`. `subagents` is a list in the 1.0 schema, not a flag.
- `custom["https://agents.vymalo.com/a2a/extensions/release-channels/v1"] = {defaultChannel, channels, revisions}` only when the card advertises the extension.

More keys: [extensions](capabilities-extensions.md), [sessions and A2UI](capabilities-sessions.md).
