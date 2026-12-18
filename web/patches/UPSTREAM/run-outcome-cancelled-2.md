# Run outcome `cancelled`, continued

Part of [Run outcome `cancelled`](run-outcome-cancelled.md).

**Minimal repro.** An agent whose run ends `RUN_STARTED`, `RUN_FINISHED{outcome:{type:"cancelled"}}`:

```ts
class CancelledAgent extends AbstractAgent {
  run() {
    return of<BaseEvent>(
      { type: EventType.RUN_STARTED, threadId: "t", runId: "r" },
      { type: EventType.RUN_FINISHED, threadId: "t", runId: "r", outcome: { type: "cancelled" } },
    );
  }
}
const { result } = renderHook(() => useAgUiRuntime({ agent: new CancelledAgent() }));
await act(() => result.current.thread.append("hi"));
result.current.thread.getState().messages.at(-1)?.status;
// today:    { type: "complete", reason: "unknown" }
// expected: { type: "incomplete", reason: "cancelled" }
```

**Proposed change.** Add `{ type: "cancelled" }` to `AgUiRunFinishedOutcome`; accept it in
`parseRunFinishedOutcome`; in `RunAggregator`'s `RUN_FINISHED` case, treat it like `RUN_CANCELLED`
(status `incomplete`/`cancelled`, open subagent runs closed with that status, interrupts cleared).
Three small hunks, no behaviour change for the other outcomes. Our test:
`web/src/features/chat/lib/agui/runtime-goldens.dom.test.tsx` (the `cancel` golden fails without it).

