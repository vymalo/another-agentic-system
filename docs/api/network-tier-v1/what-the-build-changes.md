# Network tier: what the build changes

Part of [the network tier extension (v1)](../network-tier-v1.md).

| Place | Change |
|---|---|
| Orchestrator | the closed `NetworkTier` enum; the checks of [section 7](7-the-orchestrator.md); `networkTier` on `user_message` and `agent_status`; the adapter that activates the extension; the dispatcher's second card read; `maxNetworkTier` on a role |
| [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json) | the event member, the inbound row, the projected metadata, `custom[<uri>]` with its params, `Me.maxNetworkTier`, `auth.roles.<role>.maxNetworkTier` |
| Web | the chip, `Me.maxNetworkTier`, the tier on a message |
| adam-rs | the card, the message, the echo and, for run pods, the proxy (its ADR) |

The orchestrator and the web are [built](as-built.md). Adam-rs is not.

[Conformance](conformance.md) lists what a build is tested for.
