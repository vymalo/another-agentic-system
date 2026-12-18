# A2A extensions: interaction and output

Part of [the extension index](extensions.md#the-table).

| Extension | URI suffix | Status | What it is for | Contract |
|---|---|---|---|---|
| **Steer** | `steer/v1` | ✅ built · orchestrator, adam-rs | A message sent to a running task, read at the agent's next step. | [`steer-v1.md`](steer-v1.md), ADR 0036 |
| **Text stream** | `text-stream/v1` | ✅ built · orchestrator, web | An agent's reply as it is written, and its reasoning marked, relayed live and logged once. | [`text-stream-v1.md`](text-stream-v1.md), ADR 0027, 0044 |
| **Usage** | `usage/v1` | ✅ built · orchestrator, web, adam-rs (2026-10-09) | The tokens of each model call and a task's totals (with the `sandbox` member), attributed to the agent and its sub-agents. | [`usage-v1.md`](usage-v1.md), ADR 0056 |
| **A2UI** (not ours) | `https://a2ui.org/a2a-extension/a2ui/v1.0` | ✅ built · **v1.0 only**, the hard cutover of [ADR 0075](../architecture/09-architecture-decisions.md); `…/a2ui/v0.9.1` is not detected ([card entry](ui-catalog-v2/2-digest-version-and-the-lock/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)) | Declarative surfaces from an agent; gestures come back as actions. The orchestrator relays, the web draws. | [`agui.md`](agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui), ADR 0013 |
