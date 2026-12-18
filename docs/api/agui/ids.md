# AG-UI ids

Every id is derived from the log, so every replica and replay agrees. Card and subagent ids are on the pages that frame them.

| Id | Rule |
|---|---|
| `threadId` | The thread UUID, minted by the consumer on its first run (else 400). Mint a time-ordered **UUIDv7**, as the web does: a random v4 shuffles the newest-first list. A new thread with a **version 8** UUID is 400: v8 is reserved for the job ids `start_job` derives from a `client_request_id` (ADR 0019); existing threads are unaffected |
| `runId` | `user_message.data.runId` when the run came from AG-UI, else `run-<seq>` of the event that opened the run |
| user `messageId` | `user_message.data.messageId` (the AG-UI message id), else `evt-<seq>` |
| agent `messageId` | `agent_message.data.messageId` (the A2A message id, or the id of the stream that wrote it: also its [live text](words/live-text.md)); `st-<seq>` for the words of an `agent_status` (`completed`, `input_required`, `auth_required`) |
| reasoning `messageId` | `agent_reasoning.data.messageId`, the reasoning stream's own id (also its [live reasoning](words/reasoning.md)); a client may send it back (`role: "reasoning"`) |
| interrupt `id` | `int-<seq>` of the `agent_status` that asked for input |
| SSE `id:` | `<seq>` on the last frame produced for that log event, only when no text message **of the log** is open. A live frame never has one and does not hold one back |

