# Questions: 8. The orchestrator

Part of [questions (v1)](../questions-v1.md).

| Step | What the orchestrator does |
|---|---|
| The agent pauses with a set | Checks the set and records `questions_asked {askId, set}` in the log. The `RUN_FINISHED` interrupt carries the set in `metadata["vymalo.questions"]` and a generated `responseSchema` ([`agui.md`](../agui.md)). |
| The set breaks a rule | Records a warning and shows the status message's text part as one `text` question, so the person can still answer in words. |
| The agent pauses with no set | Any A2A `input-required` becomes a set of one required question, `{id: "answer", kind: "text", multiline: true}`, with the agent's message above it. The answer goes back as text. |
| A run with `resume` `{answers}` | Checks the answer ([section 7](7-checks-and-codes.md)). A refused answer is 422 with its code. Else it records `questions_answered {askId, outcome, answers}` and sends the agent the answer. |
| A new user message on a waiting thread | Answers the set as words, as today. |
| A child-session `start` on a waiting thread | Starts the helper and leaves the set waiting ([section 9](9-explore.md)). |
| `getAgentCapabilities` | Lists the limits under `custom["vymalo.questions"]` when the live card lists the extension. |

The chat API's schemas carry the set and answer as JSON and do not change shape. `adam-questions` generates the interrupt's `responseSchema`. Each entry takes the question's `prompt` as `title` and `description` as `description`. It also declares the optional entry `description`, the person's note.
