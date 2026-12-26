# A person's skill library

Each person may keep skills of their own, apart from their cloud agents ([ADR 0140](../../../architecture/09-architecture-decisions.md)). It is off by default: the [procedures](../../reference/cloud-agents-skills.md) then answer 404 `skill_library_off`.

| Key | Meaning |
|---|---|
| `cloudAgents.skills.library` | `true` gives each person a library. It needs `cloudAgents` |

**What it keeps.** A skill has a title, the fields of [a form's skill](cloud-agent-skills.md) and where it came from. One is at most `maxSkillBytes`. A person has at most 1000, and 64 MiB together.

**A copy, not a link.** A cloud agent gets a copy in its form. A change or a delete in the library changes no cloud agent.

**No fetch.** The orchestrator reads no repository. The person's app reads it and sends the text. It names the repository, the folder and the commit, which the orchestrator only keeps.

**Hidden text is refused.** A character that draws nothing gives 422 `skill_invalid` with the rule `hidden_character`. A person cannot check what they cannot see, and a model can read it. The rule holds for the library only, so a cloud agent that works today keeps working.

**Whose it is.** Only the owner reads a skill. Deleting an account deletes the person's skills, also while the library is off.
