# The orchestrator's configuration file: cloudAgents (6 of 8)

[All parts](../cloud-agents.md)

- **A skill grants no tool.** The orchestrator writes the frontmatter (`name` and `description`) itself. A `text` whose first line is `---` is refused
  with `rule` `frontmatter`, so a skill cannot set `allowed-tools`, a model or any other setting. A key of a skill that the form does not have is not read.
  The agent's tools stay the form's `toolServers`.
- **Size.** One skill is at most `maxSkillBytes` (**default 256 KiB, not decided by the owner**; a deployment sets it). All of an agent's skills are at most `maxTotalBytes`. The count is at most 1000.
- **Refusals** are `422` `cloud_agent_invalid` with `field` `skills[<index>].name`, `.description`, `.text` or `.files[<path>]`, or `skills[<index>]` for the size, or `skills` for the count and the total. The rules are `empty`, `too_long`, `too_many`, `control_character`, `line_break`, `frontmatter`, `format` and `duplicate`.
- **Who reads the text.** The owner's list carries each skill with its text. A member of a shared cloud agent sees a skill's name and description only, never its text. Invitations are not built yet, so today only the owner reads.
- **No fetch.** The orchestrator fetches no skill from a git URL. A skill is the text a person sends.
- `getCloudAgentOffer` answers `skills: { maxSkills, maxSkillBytes, maxTotalBytes }`.
