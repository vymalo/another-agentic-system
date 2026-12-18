# Observed, not patched, continued

Part of [Observed, not patched](observed-not-patched.md).

**Repro.** *Verified 2026-09-29:*

```ts
fromAgUiMessages([
  { id: "u1", role: "user", content: "hi" },
  { id: "a1", role: "activity", activityType: "vymalo.status", content: { status: "working" } },
  { id: "m1", role: "assistant", content: "hello" },
  { id: "a2", role: "activity", activityType: "vymalo.status", content: { status: "completed" } },
]);
// the assistant message carries text, and the a2 data part; a1 is gone
```

**Proposed change.** Keep an owner-less activity as an assistant message of its own (content: the
data part). We did not patch it because the web never restores through `fromAgUiMessages`: it
replays the connect stream through the run aggregator, which keeps every activity
([`../README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#the-chat-layer)).

Continued: [observed-not-patched-2](observed-not-patched-2.md).
