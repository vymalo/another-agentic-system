# cloudAgents: limits, instructions, idle

A `limit` needs `auth.mode` `edge` or `jwt_or_edge`, because the tier comes from the edge's stamp. The orchestrator reads the header only on a request the edge authenticated and sends the limit to the platform as `Owner-Agent-Limit`. The header lowers the platform's own limit and never raises it.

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

**Instructions that open a frontmatter block are refused.** The agent engine reads a file whose first line is `---` as settings (tools, model, limits). A create or update whose `instructions` start with such a line (after an optional byte order mark, ending in whitespace) is refused. The answer is `422` `cloud_agent_invalid` with `field` `instructions` and `rule` `frontmatter`. A `---` line later is a Markdown rule and is accepted.

**A cloud agent always sleeps when idle**, after the form's `idleTimeout`. A send to a sleeping agent waits out its wake. The platform holds the request up to 60 s. The A2A client's `call_timeout` is 75 s: the wake plus 15 s for the first answer.

**In the Helm chart**, `orchestrator.cloudAgents` is this section as given; empty by default, so the feature is off. The chart refuses a value without `orchestrator.provisioner.url`, one that is not a map, and a form that sets `audience`.
