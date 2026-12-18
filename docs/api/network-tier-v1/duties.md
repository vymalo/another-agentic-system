# Network tier (v1): the agent's duties

Part of [A2A extension: network tier (v1)](../network-tier-v1.md).

## 5. The agent's duties

1. **Never exceed the tier.** What a child process or sub-agent runs counts as the agent's own.
2. **Say which tier it worked under**: `{"tier": "<tier>"}` in the task's `metadata` on the first `Task` of the stream and whenever it changes.
3. **Say which tier a failed step needed.** A step that fails for lack of network below `open` is not retried by another route. The agent says what failed and the lowest tier that would allow it (`allow-list` for a listed registry, else `open`), then does the rest. An ordinary answer, not an error.

| Situation | The agent answers |
|---|---|
| The named tier is one it does not honour, or `tier` is missing or invalid | An A2A error (its choice which) |
| A step needs more network than the tier gives | An answer naming the tier it needs |
| The extension is not activated | It reads no tier and works under `default` |
