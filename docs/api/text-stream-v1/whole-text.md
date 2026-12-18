# Text stream: the whole text

The agent states the whole text of a stream **once**, as a status message. It has one text part (the concatenation of the chunks) and, in the **message's `metadata`**:

```json
{"https://agents.vymalo.com/a2a/extensions/text-stream/v1": {"streamId": "run-9-m2-a1b2c3d4"}}
```

It goes on a `working` status (words before a tool call, best effort: if lost, the screen shows them until the turn ends). It goes on the status that **ends the turn** (`completed`, `input_required`, `auth_required`) too. That one is **durable**: it is what the log holds if every chunk was lost.

For a valid marker (`streamId` of 1 to 128 printable bytes) and non-blank text, the orchestrator writes:

1. one `agent_message` `{messageId: S, text, final: true, purpose}` under the key `a2a:msg:S`, so a replay, resubscribe and poll collapse into one;
2. then the status itself. A `working` status has **no `detail`**. A turn-ending status **keeps its `detail`**.

A status that carries a [step](../steps-v1/3-the-report.md#3-the-report) is a step: the marker is ignored, as is one that does not validate.
