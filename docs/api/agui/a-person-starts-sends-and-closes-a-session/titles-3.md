# AG-UI binding: A person starts, sends and closes a session (10 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

`source` is `user` for a rename and `model` for a title the orchestrator had a model write after the agent's first reply
([ADR 0005](../../../architecture/09-architecture-decisions.md): at most twice per thread, never once a person has
renamed it, and never at all when no title model is configured); the log has no event for the first words of the first
message. The event is attributed to the person who renamed, or to the orchestrator for a model's title. A model's title
comes after the agent's reply, so a live viewer reads it as a `STATE_SNAPSHOT` in the run that is still open, or as a run of
its own that holds only that snapshot (the thread has finished by then), which the web drops. The sidebar's list (`GET /api/threads`) reads the thread's stored title, which
the rename has already changed when `patchThread` answers.

Goldens: `title.events.json` (a rename while the thread works, another after it was cancelled),
`agui/title.agui.json` (what a live viewer reads for it) and `agui/connect-title.agui.json` (what a viewer that
connects after a rename of a finished thread reads).
