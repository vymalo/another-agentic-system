# Text stream: reasoning in the orchestrator

Part of [text stream (v1)](../text-stream-v1.md), [section 6](6-reasoning.md).

**What it does.** It relays the pieces live on a lane of their own (as in section 5), so a viewer never shows them as the reply. It also collects them. When the stream ends it logs one `agent_reasoning` event `{messageId: <stream id>, text, truncated?}` under the key `a2a:<task>:reasoning:<stream id>`. In AG-UI these are the five `REASONING_*` events of [Reasoning](../agui/words/reasoning.md), not `TEXT_MESSAGE_*`.

**Limits.** The logged text is at most 32 KiB, cut at a character. `truncated: true` says so, and also marks a reasoning that lost a piece or whose agent gave up. A stream whose first chunk (offset 0) the orchestrator did not see (a resubscribe after a drop) is relayed, not logged. So is one that is only blanks.

**Version skew.** A reader that does not know `kind` takes a reasoning chunk for a reply chunk that is never stated. It may show it as the reply. Deploy the orchestrator that reads `kind` first, the agents that send it after. A reader that knows `kind` ignores a kind it does not know, so a later kind is safe to send.

**Privacy.** Reasoning can quote what the model read. It is working detail. It is shown to the thread's owner and to a reader allowed step inputs and outputs, not to a public reader by default ([ADR 0044](../../architecture/09-architecture-decisions.md)).
