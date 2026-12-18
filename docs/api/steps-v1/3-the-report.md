# Steps: 3. The report

Part of [the steps extension (v1)](../steps-v1.md).

A step is a `TaskStatusUpdateEvent` with `status.state` `working`. Its `status.message` has one text part, a plain label that a client without the extension shows. The step is in the message `metadata` under the URI:

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/steps/v1": {
  "id": "acp:call_2:toolu_01",
  "parentId": "tool:call_2",
  "kind": "command",
  "label": "npm test",
  "state": "running",
  "icon": "execute",
  "detail": "12 passed, 1 failed",
  "input": {"command": "npm test", "cwd": "web"}
}}
```

| Member | Required | Meaning |
|---|---|---|
| `id` | yes | 1 to 128 printable bytes, unique in the task. The orchestrator prefixes the task id. |
| `parentId` | no | The id of an earlier step of the task. Absent: a top step, under the agent. |
| `kind` | no | `subagent` (its steps nest under it), `tool`, `command`, or `message`. Absent or unknown: `tool`. |
| `label` | yes | One line of plain text, at most 200 characters (more ends in `…`). |
| `state` | yes | `running`, `waiting` (for a permission, a person or a step), `completed`, `failed`, `canceled`. The last three end the step. |
| `icon` | no | See [icons](icons.md). |
| `detail` | no | Plain text, a result or failure, at most 1000 characters (more ends in `…`). |
| `input` | no | A JSON object: the tool's arguments. See [input and output](input-and-output.md). |
| `output` | no | `{text, truncated?, bytes?, error?}`: what the tool returned, sent on the end. |

See [how reports behave](report-semantics.md).
