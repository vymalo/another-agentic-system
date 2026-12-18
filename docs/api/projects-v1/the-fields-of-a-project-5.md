# Projects (v1): The fields of a project, part 5

Part 5 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

| Member | Rule | `at` on error |
|---|---|---|
| `worktrees` | a boolean. `true`: each chat gets its own worktree and branch in every repository of the project. `false`: one shared checkout and one chat at a time. **Either in a cloud project and in a local one** (the owner's, row 15). It is the project's per-repository choice, not a default | `repositories.<i>.worktrees` |

A repository **outside the project** is not a member of this table. A chat may ask for one and **the person's yes** decides, each time (the owner's,
row 17); it is never added to the project by that yes. A **mirror** of a repository is not a field either: it is kept **per repository** in the
repository bank, not per project and not per person (the owner's, row 16).

Next: [The members](the-fields-of-a-project-6.md).
