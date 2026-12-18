# Thread tools: `turn_output`

Part of [the tools](the-tools.md).

An agent says "this is my answer" before it is done ([ADR 0031](../../architecture/09-architecture-decisions.md), amendment of 2026-10-02). It serves an agent that shows its answer and keeps working, or whose last words are not the answer. An agent whose card does not list the extension is unchanged: its last words are its answer.

Input: `{"text": "<the answer as Markdown, 1 to 65536 bytes>"}`, required, no other member. Output, as `structuredContent` and the same JSON as text: `{"delivered": true}`.

The description tells the model: call it once the answer is ready, with the whole answer as Markdown. The person is shown it as your answer and everything else is working notes, so it must be complete on its own, result first. Then finish with one short line. A later call in the same turn replaces the answer; a call after the turn is over is an error.

The orchestrator records one `agent_message` by the token's agent (with the revision its binding says):

```json
{"kind": "agent_message", "data": {"messageId": "out-<jti>-<n>", "text": "...", "final": true,
                                    "purpose": "answer", "via": "turn_output"}}
```

`<jti>` is the token's message id and `<n>` counts the token's announcements in the turn from 1. The AG-UI projection puts `purpose` and `via` on `TEXT_MESSAGE_START` as `vymalo.purpose` and `vymalo.via` ([`agui.md`](../agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words)). [Acceptance and replacement](turn-output-rules.md).
