# My skills

[Index](../reference.md).

A person's own skills, apart from their cloud agents. Off unless the deployment sets `cloudAgents.skills.library`; see [what it keeps](../config/platform/skill-library.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMySkills` | query | Lists the person's own skills by title, without their texts, and says how much room is left. | `query?`: `String`, `limit?`: `Int`, `offset?`: `Int` | `MySkillList` |
| `getMySkill` | query | Reads one of the person's own skills, whole. | `id`: `String` | `MySkill` |
| `createMySkill` | mutation | Saves a skill of the person's own, after the checks of a form's skill and one for hidden characters. | `body`: `CreateMySkillRequest` | `MySkill` |
| `updateMySkill` | mutation | Changes a skill that is still at the revision that was read; its name stays. | `id`: `String`, `body`: `UpdateMySkillRequest` | `MySkill` |
| `deleteMySkill` | mutation | Deletes a skill; the cloud agents that have a copy keep it. | `id`: `String`, `revision?`: `String` | `NoContent` (`{}`) |
