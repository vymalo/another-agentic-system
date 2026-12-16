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
| `forms` | The platform's agent form of each kind a person may make. Only `folder` is accepted today; `coder` needs the GitHub App flow, which is not built. The orchestrator sets `name`, `owner`, `account`, `suspend`, `title`, `description`, `tags`, the model's `endpoint` and `model`, and the folder's `instructions.md`, so a form may not hold them. A form may hold a `model` mapping with the platform's other model settings, such as `auth: injector` (the platform refuses a keyless endpoint without it): the orchestrator merges the person's `endpoint` and `model` into it and keeps every other key. `agent.kind` must be the key's kind. **Leave `audience` out.** The orchestrator never sends one, so the platform lists a person's agent to administrators alone; its owner reaches it through the orchestrator's own procedures. The Helm chart refuses a form that sets it. **Every form carries `idleTimeout`** ([ADR 0132](../../architecture/09-architecture-decisions.md)): a string of digits and `s`, `m` or `h` (`10m`), from `1m` to `24h`, the platform's own bounds for `spec.scaling.idleTimeout`. A form without it, or with another value, stops the process at start. The orchestrator passes it on unchanged, and a person's input never sets or removes it. |
| `models` | The models a person may pick, 1 to 32, in the order the app lists them. Each has an `id` (1 to 64 of `a-z`, `0-9`, `.`, `_`, `-`, unique), a `label` (1 to 80 characters), and the platform's `endpoint` and `model` alias. |
| `toolServers` | The ids of `toolServers` a person may give their agent, at most 64. Each is attached to every new thread of that agent. Absent: none. |
| `skills` | Optional. The sizes of a cloud agent's skills, below. |
| `skills.maxSkillBytes` | The most bytes of one skill, its description, text and files together: 1 KiB to 16 MiB. Absent: 262144 (256 KiB). |
| `skills.maxTotalBytes` | The most bytes of all the skills of one cloud agent: 1 KiB to 64 MiB, not less than `maxSkillBytes`. Absent: 8388608 (8 MiB). |
| `limit` | Optional. The most cloud agents a person may have, by the tier the edge stamps. |
| `limit.tierHeader` | The header of the edge's stamp that carries the tier: lower case, `x-` and then letters, digits and `-`. It may not be a header of the person's identity (`x-edge-sub` and the like). |
| `limit.tiers` | The limit of each tier, at least 1 each. A tier is 1 to 64 of `a-z`, `0-9`, `.`, `_` and `-`. |
| `limit.unknown` | The limit of a person whose tier is not in `tiers`, or who has none, at least 1. A person whose tier cannot be read gets it (fail closed). |

**Instructions that open a frontmatter block are refused.** The agent engine reads a file whose first line is `---` as
settings for the agent (its tools, model and limits). A create or an update whose `instructions` start with such a line is refused. The line may follow
a byte order mark and end in whitespace. The answer is `422` `cloud_agent_invalid` with `field`
`instructions` and `rule` `frontmatter`. A `---` line later in the text is a Markdown rule and is accepted.

## Skills in a form

A form has a `skills` list ([ADR 0131](../../architecture/09-architecture-decisions.md), amendment 14). Send `[]` for none. An update replaces
the whole list, so a skill left out is removed. The orchestrator writes each skill to the agent's folder as
`skills/<name>/SKILL.md`, in the Agent Skills format. The agent's prompt holds only a skill's name and description; the engine loads the text
when the agent uses the skill.

| Field | Rule |
|---|---|
| `name` | 1 to 64 of `a-z`, `0-9` and `-`; no `-` at either end and no `--`; unique in the form. |
| `description` | One line of 1 to 1024 characters: when to use the skill. |
| `text` | The Markdown body, not empty, no control character. |
| `files` | Optional. Text files by path under `references/` or `assets/`, at most 32, at most 4 path segments, no segment that starts with `.`. |

- **A skill grants no tool.** The orchestrator writes the frontmatter (`name` and `description`) itself. A `text` whose first line is `---` is refused
  with `rule` `frontmatter`, so a skill cannot set `allowed-tools`, a model or any other setting. A key of a skill that the form does not have is not read.
  The agent's tools stay the form's `toolServers`.
- **Size.** One skill is at most `maxSkillBytes` (**default 256 KiB, not decided by the owner**; a deployment sets it). All of an agent's skills are at most `maxTotalBytes`. The count is at most 1000.
- **Refusals** are `422` `cloud_agent_invalid` with `field` `skills[<index>].name`, `.description`, `.text` or `.files[<path>]`, or `skills[<index>]` for the size, or `skills` for the count and the total. The rules are `empty`, `too_long`, `too_many`, `control_character`, `line_break`, `frontmatter`, `format` and `duplicate`.
- **Who reads the text.** The owner's list carries each skill with its text. A member of a shared cloud agent sees a skill's name and description only, never its text. Invitations are not built yet, so today only the owner reads.
- **No fetch.** The orchestrator fetches no skill from a git URL. A skill is the text a person sends.
- `getCloudAgentOffer` answers `skills: { maxSkills, maxSkillBytes, maxTotalBytes }`.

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
