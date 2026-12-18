# Sessions started and closed by a person

A person starts a helper from the parent (`POST /api/threads/{parent}/sessions`, `startChildSession`), talks to it in the child thread (`runAgent` on the child, `cancelThread`). The person closes it (`POST /api/threads/{child}/session/close`, `closeChildSession`). Three cards carry it (ADR 0072).

States of the start: `starting` (`child_session_start_asked`) → `opened` or `failed` (`child_session_start_ended`).

- **`vymalo.sessionStart`** (parent's stream, `session-start-<request>`, `replace: true`; [fields](../outbound/frames-sessions-person.md)): `threadId` and `session` come with `opened`, `reason` with `failed`. `agent` and `description` are the person's words; `reason` is the agent's and **untrusted**. It holds no prompt: that is the child thread's first message. The person's `child_session_opened` follows.
- **`vymalo.session` in the parent** gains `by: "person"` when a person started it (absent for the agent's own).
- **`vymalo.session` in the child** (`session-self`, said again at each close request and state change). A composer is hidden when `state` is `closed`. It says "Closing..." while `closing`. It offers Stop & send only when `keepOpen`.
- The person's messages in a child (prompt, later rounds, steers) are ordinary text frames.
