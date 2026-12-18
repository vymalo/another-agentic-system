# Prompts: the audience

Part of [prompts (v1)](../prompts-v1.md). Vectors: [`prompts.json`](../examples/prompts/prompts.json).

`audience` is a list of role values from the roles claim of a person's credential ([ADR 0045](../../architecture/09-architecture-decisions.md)): each 1 to `MAX_AUDIENCE_VALUE` bytes, every byte 0x21-0x7E (no space or non-ASCII). `"*"` means everybody and is allowed only alone. At most `MAX_AUDIENCE`, counted once each (`["a", "a"]` is `["a"]`). The set is stored and returned sorted by bytes. Empty is private. A violation is `bad_audience`.

**Who sees it.** A caller sees a shared prompt when the audience holds `"*"` or one of the values of their roles claim, byte for byte (`Team` is not `team`). There is no administrator exception ([ADR 0039](../../architecture/09-architecture-decisions.md)). The roles are the credential's, not those `auth.roles` defines. A sharer MAY name roles they do not hold.

**A non-owner sees** `id`, `name`, `title`, `description`, `body`, `variables`, `revision`, `updatedAt`, `own: false`; never the owner, audience or creation time. Outside the audience: 404 on every route, as for an id that never existed. An audience member gets 200 on `getPrompt` and `renderPrompt` and 404 on the two writes.

**The permission.** A write whose resulting audience is not empty needs `prompts.share` (`getMe` lists it). No role holds it by default and `admin` does not imply it. An `updatePrompt` that names no `audience` on a shared prompt, by a person who lost it, is 403 `forbidden`. Only `audience: []` and `deletePrompt` are accepted.
