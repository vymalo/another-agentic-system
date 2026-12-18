# Child sessions: conformance, continued

Part of [child sessions (v1)](../child-sessions-v1.md). Continues [conformance](6-closing-a-session-10.md).

- a `close` with `delete` deletes the session: its `closed` event says `deleted: true`. The sessions object never lists it again, its place under `maxOpen` is free, and its context and rounds are `TaskNotFound`
- a start or a message past the limit of working rounds, and a message past the limit of rounds, is `UnsupportedOperation` with words
- a message to an idle session starts round 2, which continues round 1's conversation
- a message to a working session is delivered into its round, and one naming the round is a steer only under `steer/v1`
- a round that fails, asks (`blocked`) or is canceled is reported so;

Next: [part 11](6-closing-a-session-11.md).
