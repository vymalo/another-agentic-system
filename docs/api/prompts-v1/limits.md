# Prompts: limits and gaps

Part of [prompts (v1)](../prompts-v1.md).

**Not in this version:**

- Attachments, files or pictures in a prompt, and an `images` question.
- Folders, tags, search or ordering by the person: the list is by id and a client sorts it.
- History of earlier revisions, and copying a shared prompt (a client reads it and creates its own).
- A per-person rate limit on render.
- Unicode beyond the code points named: no normalisation, look-alike or mixed-script check. A shared title can still mislead, so a client draws it as plain text and says who may read it.

**Tightening a save rule later** changes what a stored row may hold: it needs a migration, or a reader that reads leniently. A store reads a row back through the same rules ([ADR 0070](../../architecture/09-architecture-decisions.md), *what the build settled*).

**API gaps.** None new. This page closes one gap of [ADR 0067](../../architecture/09-architecture-decisions.md): `deletePrompt` takes an optional `revision`, as does `deleteUserToolServer` ([`userToolServers`](../config/usertoolservers/every-key-continued.md#usertoolservers)).
