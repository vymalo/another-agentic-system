# Projects (v1): The fields of a project: A repository

Part 4 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

### A repository

| Member | Rule | `at` on error |
|---|---|---|
| `name` | `^[a-z0-9][a-z0-9-]{0,31}$`; unique in the project (the alias a chat and an agent use) | `repositories.<i>.name` |
| `url` | **required for a cloud project, allowed for a local one**: an `https` URL with a host and a path and no user name or password, or an SSH form `<user>@<host>:<path>`; at most `MAX_URL` bytes | `repositories.<i>.url` |
| `path` | **required for a local project, refused for a cloud one**: a non-empty absolute path of at most `MAX_PATH` bytes, no U+0000 | `repositories.<i>.path` |
| `defaultBranch` | 1 to `MAX_BRANCH` bytes; no control character or space; none of `~ ^ : ? * [ \`; not starting with `-` or `/`; not ending with `/`, `.` or `.lock`; no `..`, `//` or `@{` (the refusals of `git check-ref-format` that matter here: *unverified* that this is all of them) | `repositories.<i>.defaultBranch` |

Next: [part 5](the-fields-of-a-project-5.md).
