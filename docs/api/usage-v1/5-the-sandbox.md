# Usage: 5. The sandbox

Part of [usage (v1)](../usage-v1.md).

An agent whose tools run commands in an environment can say what that cost: the time its commands used. The `sandbox` member sits beside `totals` in the totals object, at the same moments ([section 4](../usage-v1.md)). It is in the task's metadata when the task ends or pauses, cumulative for the run so far, for every reader of the task. The orchestrator keeps the latest.

It is data on the task like the totals. There is no call report for it, no `working` update carries it, and it adds no event, header or card entry. A client that predates it ignores it.

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/usage/v1": {
  "totals": [ ... ],
  "sandbox": {
    "environment": "kubernetes",
    "usage": [ {"cpuMillis": 250, "memoryBytes": 536870912, "commands": 12, "milliseconds": 81234} ]
  }
}}
```

`totals` is present whenever the object is, `[]` for a run that made no model call. So a run that only ran commands still reports.

Continues in [part 2](5-the-sandbox-2.md).
