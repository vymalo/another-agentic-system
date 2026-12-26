# Skills in a cloud agent's form

A form has a `skills` list ([ADR 0131](../../../architecture/09-architecture-decisions.md), amendment 14). Send `[]` for none. An update replaces the whole list, so a skill left out is removed. The orchestrator writes each skill to the agent's folder as `skills/<name>/SKILL.md` in the Agent Skills format. The prompt holds only a skill's name and description; the engine loads the text when the agent uses it.

| Field | Rule |
|---|---|
| `name` | 1 to 64 of `a-z`, `0-9`, `-`; no `-` at either end and no `--`; unique in the form |
| `description` | one line of 1 to 1024 characters: when to use the skill |
| `text` | the Markdown body, not empty, no control character |
| `files` | optional text files by path under `references/` or `assets/`, at most 32, at most 4 path segments, no segment starting with `.` |

The app can add a skill from the person's own [library](skill-library.md) or from the [skills catalogue](marketplace.md). `getSkillMarketplaceItem` answers the skill in this shape, and the person's form sends it in `skills` like one written by hand. The catalogue is read only and holds nothing of a person.
