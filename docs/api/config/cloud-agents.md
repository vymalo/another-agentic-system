# The orchestrator's configuration file: cloudAgents

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `cloudAgents`

A person's own cloud agents ([ADR 0131](../../architecture/09-architecture-decisions.md)): agents a person makes,
lists and deletes from the app. **Absent is off.** Nothing changes, and `--print-config` prints nothing of it.

The section needs a `provisioner` section. A cloud agent is made on the platform through that section's URL and
credentials.

**No limit by default.** Without `limit`, a create carries no limit, and the platform's own setting applies. The
platform has none by default either.

| Key | Meaning |
|---|---|
| `forms` | The platform's agent form of each kind a person may make. Only `folder` is accepted today; `coder` needs the GitHub App flow, which is not built. The orchestrator sets `name`, `owner`, `account`, `suspend`, `title`, `description`, `tags`, `model` and the folder's `instructions.md`, so a form may not hold them. `agent.kind` must be the key's kind. **Leave `audience` out.** The orchestrator never sends one, so the platform lists a person's agent to administrators alone; its owner reaches it through the orchestrator's own procedures. The Helm chart refuses a form that sets it. **Every form carries `idleTimeout`** ([ADR 0132](../../architecture/09-architecture-decisions.md)): a string of digits and `s`, `m` or `h` (`10m`), from `1m` to `24h`, the platform's own bounds for `spec.scaling.idleTimeout`. A form without it, or with another value, stops the process at start. The orchestrator passes it on unchanged, and a person's input never sets or removes it. |
| `models` | The models a person may pick, 1 to 32, in the order the app lists them. Each has an `id` (1 to 64 of `a-z`, `0-9`, `.`, `_`, `-`, unique), a `label` (1 to 80 characters), and the platform's `endpoint` and `model` alias. |
| `toolServers` | The ids of `toolServers` a person may give their agent, at most 64. Each is attached to every new thread of that agent. Absent: none. |
| `limit` | Optional. The most cloud agents a person may have, by the tier the edge stamps. |
| `limit.tierHeader` | The header of the edge's stamp that carries the tier: lower case, `x-` and then letters, digits and `-`. It may not be a header of the person's identity (`x-edge-sub` and the like). |
| `limit.tiers` | The limit of each tier, at least 1 each. A tier is 1 to 64 of `a-z`, `0-9`, `.`, `_` and `-`. |
| `limit.unknown` | The limit of a person whose tier is not in `tiers`, or who has none, at least 1. A person whose tier cannot be read gets it (fail closed). |

**Instructions that open a frontmatter block are refused.** The agent engine reads a file whose first line is `---` as
settings for the agent (its tools, model and limits). A create or an update whose `instructions` start with such a line is refused. The line may follow
a byte order mark and end in whitespace. The answer is `422` `cloud_agent_invalid` with `field`
`instructions` and `rule` `frontmatter`. A `---` line later in the text is a Markdown rule and is accepted.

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

## In the Helm chart

`orchestrator.cloudAgents` in `values.yaml` is this section, written to the configuration as given. It is empty by default, so the
configuration has no `cloudAgents` key and the feature is off. The chart refuses a value without `orchestrator.provisioner.url`, a value
that is not a map, and a form that sets `audience`.
