# A2A extension: child sessions (v1): 6. Closing a session, part 2

Part 2 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

- An idle session closes at once, by a task of its own in the child context (it calls no model and is reported only as `closed`).
  A working one closes when its round ends; with `"cancel": true` its round is canceled first.
- **`delete: true`** deletes the session instead of only closing it (adam-rs ADR 0054 decision 10): it implies `cancel: true`,
  so a working round is canceled first, and the session is then **gone** — never in a sessions object and never listed, its
  place under `maxOpen` freed, every later message and every tool call refused as for a session that never existed, and a
  request about its context or one of its rounds `TaskNotFoundError`. A deleted session is never reopened (no closed session
  is). Its runs stay in the agent's store until retention purges them.
- The answer is a task of the child context whose session says `closed` (it was idle) or the working round with `closing: true`.
  The parent task, if one runs, reports `closed` when it closes, with `deleted: true` on that event and on the closing round's
  session object when the session was deleted.

Next: [part 3](6-closing-a-session-3.md).
