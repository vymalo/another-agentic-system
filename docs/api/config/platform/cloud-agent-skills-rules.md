# Skills: what they may and may not do

- **A skill grants no tool.** The orchestrator writes the frontmatter (`name`, `description`) itself. A `text` whose first line is `---` is refused (`frontmatter`), so a skill cannot set `allowed-tools`, a model or any setting. The agent's tools stay the form's `toolServers`.
- **Size.** One skill is at most `maxSkillBytes` (**default 256 KiB, not decided by the owner**). All of an agent's skills are at most `maxTotalBytes`. The count is at most 1000.
- **Refusals** are `422` `cloud_agent_invalid` with `field` `skills[<index>].name`, `.description`, `.text` or `.files[<path>]`, `skills[<index>]` for size, `skills` for count and total. Rules: `empty`, `too_long`, `too_many`, `control_character`, `line_break`, `frontmatter`, `format`, `duplicate`.
- **Who reads the text.** The owner's list carries each skill with its text. A member of a shared cloud agent sees name and description only. Invitations are not built, so today only the owner reads.
- **No fetch.** A skill is the text a person sends, never a git URL.
- `getCloudAgentOffer` answers `skills: { maxSkills, maxSkillBytes, maxTotalBytes }`.
