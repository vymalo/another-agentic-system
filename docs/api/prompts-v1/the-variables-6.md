# A person's prompt library (v1): The variables, part 6

Part 6 of [A person's prompt library (v1): The variables](the-variables.md).

**Who sees a shared prompt:** a caller sees it when the audience holds `"*"` or **one of the values of their roles claim, compared byte for byte**
(`Team` is not `team`). **There is no administrator exception**: `admin` sees what its own roles claim sees, like anybody ([ADR 0039](../../architecture/09-architecture-decisions.md)).
The roles are the credential's, **as given**, not the roles that `auth.roles` defines. A sharer MAY name roles they do not hold, `"*"` included.

**What a person who is not the owner sees** of a shared prompt: `id`, `name`, `title`, `description`, `body`, `variables`, `revision`, `updatedAt` and
`own: false`. **Never** the owner, the audience, or when it was created. Nobody outside the audience gets any answer that says the prompt exists:
**404, the same as for an id that never existed**, on `getPrompt`, `renderPrompt`, `updatePrompt` and `deletePrompt` alike. An **audience member** gets
`getPrompt` and `renderPrompt` (200) and a 404 for the two writes: a prompt is changed by its owner.

Next: [part 7](the-variables-7.md).
