# Usage: the urgency member

`urgency` (adam-rs ADR 0098, *verified* in adam-rs `677692c1`) is `{"asked", "mechanism", "note"?}`. Each word is lower-case snake_case. A word added later follows the same rule: read each as text, and do not reject one you do not know.

| Member | Values |
|---|---|
| `asked` | Required. `interactive`, `deferred` or `bulk`: the level the call asked for |
| `mechanism` | Required. `stream`, `background`, `tier`, `off_peak` or `batch`: how it was served |
| `note` | Only when the call ran more immediately, so at more cost, than asked: `{"served", "cause"}`. `served` is a level. `cause` is `ceiling` (the deployment's ceiling is lower), `not_served` (the client does not serve the level), `retention` (the only mechanism keeps data and the deployment forbids that) or `no_capacity` (a service tier had none, so the call was repeated without it) |

```json
"urgency": {"asked": "bulk", "mechanism": "background", "note": {"served": "deferred", "cause": "ceiling"}}
```

The orchestrator **ignores `urgency`**: it does not log, project or count it, and a report that carries it is valid (a test in `orchestrator/crates/a2a-mapping`). Showing urgency or cost by mechanism is a later change.
