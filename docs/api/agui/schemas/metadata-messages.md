# Message metadata keys

| Where | Key | Shape |
|---|---|---|
| A user message's `TEXT_MESSAGE_START` | `metadata["vymalo.mentions"]` | The mentioned agents (ADR 0026), as stored: `[{agentId, label, start, end, cardUrl?}]`, UTF-16 offsets ([mentions](../props/mentions.md)) |
| same, and `RUN_STARTED` | `metadata["vymalo.person"]` | In a chat of a [shared project](../../shared-projects-v1/chats.md): the `personId` of the message's writer, or of the person the run works for. Never in another chat |
| same | `metadata["vymalo.tier"]` | The access tier picked (ADR 0061): `plan`, `edits`, `auto` or `bypass` ([tier](../props/tier.md)) |
| same | `metadata["vymalo.networkTier"]` | The network tier picked (ADR 0062): `offline`, `allow-list` or `open` ([network tier](../props/network-tier.md)) |
| same | `metadata["vymalo.origin"]` | The surface the message came in through: `schedule` (a person's schedule fired it; the web labels it "Scheduled") or `mcp`. |
| same | `metadata["vymalo.kind"]` | `"background"`, for a message nobody typed in the thread. Absent for a message a person typed: no key reads as `user` ([message kinds](../../message-kinds-v1.md)) |
| same | `metadata["vymalo.source"]` | `"notification"`, `"actor"` or `"task_result"`: where a `background` message came from. Present for a `background` message only |
| same | `metadata["vymalo.hook"]` | `{repository, number?, event}`: where the GitHub delivery that wrote a `notification` message came from. `repository` is `owner/name`, `number` is the issue or pull request number when the event has one, and `event` is `issue`, `pull_request` or `comment`. Never body text or a sender ([message kinds](../../message-kinds-v1.md)) |
| same | `metadata["vymalo.delivery"]` | `"steer"` or `"interrupt"` ([sending while an agent works](../run/send-while-working.md)), or `"wait"` in a chat of a [shared project](../../shared-projects-v1/chats.md) |
| An agent message's `TEXT_MESSAGE_START` | `metadata["vymalo.purpose"]` | `"working"` or `"answer"` (ADR 0031), when the log says. No member when it does not |
| The same `START`, beside `"answer"` | `metadata["vymalo.via"]` | `"turn_output"`: how the answer was announced when not by the status that ends the turn. Reserved: not written yet |
| An agent message's `TEXT_MESSAGE_START` | `metadata["vymalo.stopped"]` | `true`: the agent was stopped while it wrote this, so the words are the reply's beginning ([stopped replies](../../text-stream-v1/stopped.md)). Absent otherwise |
| The person's or agent's message start | `metadata["vymalo.at"]` | When the log event happened (RFC 3339, the event's `at`), on the person's `TEXT_MESSAGE_START` and on `SUBAGENT_STARTED`. The runtime's stamp is when the frame reached the browser, so show this one. A shared thread keeps it, also on an inert placeholder |
