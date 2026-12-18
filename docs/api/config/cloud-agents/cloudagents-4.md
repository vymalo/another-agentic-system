# The orchestrator's configuration file: cloudAgents (4 of 8)

[All parts](../cloud-agents.md)

| Key | Meaning |
|---|---|
| `limit.unknown` | The limit of a person whose tier is not in `tiers`, or who has none, at least 1. A person whose tier cannot be read gets it (fail closed). |

**Instructions that open a frontmatter block are refused.** The agent engine reads a file whose first line is `---` as
settings for the agent (its tools, model and limits). A create or an update whose `instructions` start with such a line is refused. The line may follow
a byte order mark and end in whitespace. The answer is `422` `cloud_agent_invalid` with `field`
`instructions` and `rule` `frontmatter`. A `---` line later in the text is a Markdown rule and is accepted.

## Skills in a form

A form has a `skills` list ([ADR 0131](../../../architecture/09-architecture-decisions.md), amendment 14). Send `[]` for none. An update replaces
the whole list, so a skill left out is removed. The orchestrator writes each skill to the agent's folder as
`skills/<name>/SKILL.md`, in the Agent Skills format. The agent's prompt holds only a skill's name and description; the engine loads the text
when the agent uses the skill.
