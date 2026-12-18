# Questions: an answer entry

Part of [questions (v1)](../questions-v1.md).

| Member | For | Rule |
|---|---|---|
| `id` | every entry | A question of the set, once. |
| `choices` | `single`, `multiple` | Option ids of that question, each once. |
| `other` | `single`, `multiple` | The Other text, 1 to 2,000 characters. On `single`, `choices` is then empty or absent. |
| `value` | `text`, `number`, `date` | A string, as the kind says. |
| `files` | `file` | File ids of this thread. |
| `skipped` | a question that is not required | `true`, and no other member but `id`. |
| `description` | every entry but a skipped one | Optional. The person's note on why they answered so: plain text, 1 to 2,000 characters. It is not the answer: a `text` answer is `value`. |
| `explored` | `single`, `multiple` | Optional. The child sessions the person started from this question's spikes. The agent may read their reports. |

An answered set has one entry per question. A missing optional question counts as skipped. `skipped` at the top and `investigate` exclude each other, and exclude a complete `answers`.

## What the agent receives

The orchestrator sends the answer as the next message of the task, in two parts:

1. a text part that sums the answers up in words, for a log and for a model that reads text only;
2. a data part of media type `application/vnd.vymalo.questions-answer+json` that holds the answer.

A file named in `files` reaches the agent as a file reference of [`file-refs/v1`](../file-refs-v1.md), under its rules.
