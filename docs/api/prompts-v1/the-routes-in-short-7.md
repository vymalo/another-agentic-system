# A person's prompt library (v1): The routes, in short: Limitations (what this is not)

Part 7 of [A person's prompt library (v1): The routes, in short](the-routes-in-short.md).

## Limitations (what this is not)

- **No attachments, no files and no pictures in a prompt**, and no `images` question.
- **No folders, tags, search or ordering by the person** in this version: the list is by id and a client sorts it.
- **No history of a prompt's earlier revisions**, and no copy of a shared prompt into one's own library (a client reads the shared prompt and creates its
  own from what it read).
- **No per-person rate limit** on render in this version.
- **Unicode.** The control-character classes and the bidirectional ones are those of the code points named above; nothing else of Unicode's tables is read
  (no normalisation, no check for look-alike characters, no check of a script's mixture): a shared title can still be misleading, which is why a client
  draws it as plain text and names who may read it.
- **A save rule that is tightened later** is a change of what a stored row may hold: it needs a migration of the stored rows, or a reader that reads
  leniently. A store reads a row back through the same rules ([ADR 0070](../../architecture/09-architecture-decisions.md), *what the build settled*).

Next: [API gaps found](the-routes-in-short-8.md).
