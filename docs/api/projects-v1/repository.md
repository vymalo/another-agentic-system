# Projects: a repository

Part of [the fields](fields.md).

| Member | Rule | `at` on error |
|---|---|---|
| `name` | `^[a-z0-9][a-z0-9-]{0,31}$`; unique in the project; the alias a chat and an agent use | `repositories.<i>.name` |
| `url` | Required for a cloud project, allowed for a local one: an `https` URL with host and path and no credentials, or `<user>@<host>:<path>`; at most `MAX_URL` bytes | `repositories.<i>.url` |
| `path` | Required for a local project, refused for a cloud one: a non-empty absolute path of at most `MAX_PATH` bytes, no U+0000 | `repositories.<i>.path` |
| `defaultBranch` | 1 to `MAX_BRANCH` bytes; no control character or space; none of `~ ^ : ? * [ \`; not starting with `-` or `/`; not ending with `/`, `.` or `.lock`; no `..`, `//` or `@{` (the `git check-ref-format` refusals that matter; unverified that this is all) | `repositories.<i>.defaultBranch` |
| `worktrees` | Boolean. `true`: each chat gets its own worktree and branch in every repository. `false`: one shared checkout, one chat at a time. Either for cloud or local (owner, row 15) | `repositories.<i>.worktrees` |

A repository outside the project is not a member. A chat may ask for one and the person's yes decides each time (owner, row 17); the yes never adds it to the project. A mirror of a repository is kept per repository in the repository bank, not per project or person (owner, row 16).
