# Safety stops

An agent's host can stop a run by itself, for example when a sandbox keeps its processors busy with nothing to show for it. The orchestrator records the stop, tells the person in one line and raises an alert for the operators. It blocks nobody: an operator decides that.

```mermaid
sequenceDiagram
  accTitle: How a safety stop reaches the person and the operator
  participant A as Agent
  participant O as Orchestrator
  participant P as Person
  participant M as Operator
  A->>O: status canceled, metadata adam.stop = "cpu_guard"
  O->>O: record person, thread, agent, check, time
  O->>P: vymalo.limit (stopped, safety_stop), then RUN_ERROR safety_stop
  O-->>M: orch_safety_stops_total{check} rises, the alert fires
  M->>O: listSafetyStops
  O-->>M: who, which thread, when
```

```mermaid
stateDiagram-v2
  accTitle: The states of a run a safety check stops
  [*] --> Working
  Working --> Stopped: canceled, with a known check
  Working --> Cancelled: canceled, with no check or an unknown word
  Stopped --> Cancelled: the record and the line are written first
  Cancelled --> Working: the person's next message
  Stopped --> PersonBlocked: never by itself, only an operator
```

## What the agent sends

The A2A status message of the `canceled` state carries the metadata key `adam.stop`. Its value is a word of a closed list. An unknown word is ignored, and the task is then cancelled as any other.

| Word | The check |
|---|---|
| `cpu_guard` | The host's guard on processor use. |

## What the person sees

One line in the thread: "A safety check stopped this run. You can send a new message. If this keeps happening, contact the operator of this deployment." It names no figure. The run ends with a `RUN_ERROR` whose `code` is `safety_stop`. The [activity](agui/schemas/activities.md) is `vymalo.limit`, with `action: stopped`.

An asked agent's stop and a team member's stop are recorded too. The thread shows them as a cancelled ask or turn.

## What an operator reads

`listSafetyStops` needs `person.block` or `admin`, as [the kill switch](kill-switch.md) does. It gives the newest 500 records, newest first: `id`, `person`, `threadId`, `agent`, `check` and `stoppedAt`. A record holds no word of the thread. The same stop is kept once, however often the agent tells it.

- A record is deleted 90 days after the stop, by the [inbox sweep](../orchestrator/retention-sweeps.md).
- It outlives the thread, so deleting a thread does not hide a stop.
- Erasing the account deletes the person's records.
- To stop the person, use the kill switch.

## The alert

`orch_safety_stops_total{check}` counts the stops a process recorded, listed at `0` from the start. No label names a person or a thread. The chart's rule `AgenticRunStoppedBySafetyCheck` fires on the first stop in 15 minutes. It is part of `alerts`, which is off by default. A log line at `WARN` names the thread and the check.
