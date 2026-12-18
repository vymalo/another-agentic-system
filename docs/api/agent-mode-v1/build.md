# Agent mode: what the build changes

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## What the build changes

- **`orchestrator/schema/chat.cstack`**, additive only. `mode` on `ThreadPatch` and on `ForkRequest` (both `additionalProperties: false`, so it must be added), on `EventData` for `user_message` beside `pick`, and the live card's modes on `Agent` and `AgentList` beside `pick`. `patchThread`, `forkThread` and the AG-UI run gain `mode_not_offered` in their 400 and 422 descriptions, and the run gains `forwardedProps` `vymalo.mode`. As with model pick, the default is not a member of `Thread`: only the answer of `patchThread` carries it.
- **The core:** a validated mode name, `user_message.mode`, a `threads.mode` column in each store (no event), the card read and the activation in the A2A client.
- **The web:** a switch beside the tier's, drawn only from a live card that lists modes.
