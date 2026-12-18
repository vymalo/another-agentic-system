# The orchestrator's configuration file: cloudAgents (7 of 8)

[All parts](../cloud-agents.md)

A `limit` needs `auth.mode` `edge` or `jwt_or_edge`, because the tier comes from the edge's stamp. The orchestrator reads
the header only on a request the edge authenticated, and sends the limit to the platform as `Owner-Agent-Limit`. The
header lowers the platform's own limit and never raises it.

```yaml
cloudAgents:
  forms:
    folder: { agent: { kind: folder, files: {} }, idleTimeout: 10m }
  models:
    - { id: m1, label: Model one, endpoint: gateway, model: alias-1 }
  toolServers: [websearch]
  # Optional. Absent: no limit.
  limit:
    tierHeader: x-edge-tier
    tiers: { basic: 2 }
    unknown: 1
```

**A cloud agent always sleeps when idle**, after the form's `idleTimeout`. A send to a sleeping agent waits out its wake. The platform holds the request for up to 60 s. The A2A client's `call_timeout` is 75 s: the wake, plus 15 s for the agent's first answer.

Each mistake stops the process at start (exit 78) and names its key.
