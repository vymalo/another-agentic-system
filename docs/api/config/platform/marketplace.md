# Every key: marketplace

The skills catalogue: skills a person browses in the app and adds to their own Kombi. **Absent is off**: `listSkillMarketplace` and `getSkillMarketplaceItem` answer 404 `skill_marketplace_off`. It needs no `provisioner`. Any signed-in person may read it. Each mistake is exit 78 naming its key.

| Key | Meaning |
|---|---|
| `skills` | at most 1000 entries, each `{ id, path }` |
| `skills[].id` | the id a call names: 1 to 64 of `a-z`, `0-9`, `-`; no `-` at either end and no `--`; unique. It need not be the skill's name |
| `skills[].path` | the skill's folder, absolute or relative to the process's working directory |

A skill folder is in the Agent Skills format. `SKILL.md` opens with a frontmatter block that holds `name` and `description` on one line each, and the rest is the skill's text. Optional `references/` and `assets/` folders hold UTF-8 text files. Bake the folders into the image or mount them.

The orchestrator reads every folder once, at start. It checks each skill with the rules of a skill in a Kombi's form ([skills in a form](cloud-agent-skills.md)). The sizes are those of `cloudAgents.skills`, or their defaults. A folder that breaks a rule stops the start, naming its entry. Change a skill by changing its folder and restarting.

```yaml
marketplace:
  skills:
    - { id: pdf-notes, path: /skills/pdf-notes }
    - { id: sql-review, path: /skills/sql-review }
```

An item is what a form's `skills` takes, so the app sends it as it is: `getSkillMarketplaceItem` answers `{ name, description, text, files }`. The list answers `{ id, name, description, size }` for each skill, by id, with `query`, `limit` (1 to 100, default 50) and `offset`.
