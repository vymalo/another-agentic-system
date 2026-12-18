# Projects (v1): The fields of a project, part 7

Part 7 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

**A local project has its owner only** (the owner's, row 19): `members` is `[]`, and any other value is 422 `local_project_members`. Whether other
people see that a local project exists is [Open](../../architecture/09-architecture-decisions.md).
**`admin` has no exception**: it reads and changes a project it does not own and is not in like anybody ([ADR 0039](../../architecture/09-architecture-decisions.md),
[`prompts-v1.md`](../prompts-v1.md)); *proposed*, to confirm.

### The access tier

`tier.ceiling` is the highest [access tier](../access-tier-v1.md) a message of a chat in the project may be sent under; `tier.default` is the tier a
message that names none is sent under. Tiers are ordered `plan` < `edits` < `auto` < `bypass`. The rules of [What a chat is run with](the-fields-of-a-project-10.md#what-a-chat-is-run-with)
read them. A project **grants no tier**: its ceiling only lowers what the person's role and the agent's card already allow, and never raises it.

Next: [The model servers](the-fields-of-a-project-8.md).
