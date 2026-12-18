# Projects (v1): The fields of a project, part 3

Part 3 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

| Member | Rule | Error |
|---|---|---|
| `revision`, `createdAt`, `updatedAt` | as a prompt's ([`prompts-v1.md`](../prompts-v1/the-routes-in-short.md#the-routes-in-short)): `revision` a string of decimal digits that grows with every write across all projects and is never given twice | |

A rule is tried in this order and **the first that fails is the error**: the shape (400 `bad_request`), then `name`, `description`, `repositories`
(each in order, a repository's members in the order of [its table](the-fields-of-a-project-4.md#a-repository)), `instructions`, `members`, `tier`, `defaultAgent` (422),
`modelServers`, `cleanup`.

Next: [A repository](the-fields-of-a-project-4.md).
