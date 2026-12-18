# A2A extension: access tier (v1): 7. The orchestrator: What the build changes

Part 15 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

## What the build changes

| Place | Change |
|---|---|
| Orchestrator | the closed `AccessTier` enum, the checks of [section 7](7-the-orchestrator.md#7-the-orchestrator), the `tier` of `user_message` and of `agent_status`, the adapter that activates the extension, the dispatcher's second read of the card, `maxTier` on a role |
| [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json) | the event member, the inbound row and the projected metadata, `custom[<uri>]` with its params, `Me.maxTier`, `auth.roles.<role>.maxTier` |
| Web | the chip, `Me.maxTier`, the tier on a message |
| adam-rs | [ADR 0061](../../architecture/09-architecture-decisions.md) |
