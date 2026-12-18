# Steps: 4. What the orchestrator logs

Part of [the steps extension (v1)](../steps-v1.md).

Each valid report becomes an `agent_step` event ([`chat.cstack`](../../../orchestrator/schema/chat.cstack)), attributed to the agent:

```json
{"seq": 5, "kind": "agent_step", "actor": {"type": "agent", "name": "coder", "revision": "rev-2"},
 "data": {"id": "task-1/acp:call_2:toolu_01", "path": ["task-1/tool:call_2"], "kind": "command",
          "label": "npm test", "state": "failed", "phase": "end", "icon": "execute", "detail": "1 failed",
          "output": {"text": "FAIL src/sum.test.ts\n1 failed, 12 passed", "error": true}}}
```

- `path` is the chain of step ids the step runs under, outermost first, at most the 8 nearest.
- `phase` is `start`, `update` or `end`.
- `input` is logged once, with the start. `output` is logged with the end.
- `ioDropped: true` marks an event whose `input` or `output` the job's budget had no room for.
- With `ORCH_STEPS_RECORD_IO=false` the log has neither.

The log is bounded: see [the ledger](step-ledger.md). A report is taken while the thread is `queued` or `working`. The first one the log keeps moves a `queued` thread to `working`, preceded by an `agent_status` `working`. In `blocked` and `verifying` a late report is dropped. For a finished thread it is refused.
