# AG-UI binding: A person starts, sends and closes a session (8 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

## Titles

A thread is created with the first words of its first message as its title, and a person can rename it at any
time, in any state of the thread, finished ones included (`PATCH /api/threads/{threadId}`, `patchThread` in the
[contract](../../../../orchestrator/schema/chat.cstack)). The rename is one commit: the `thread_titled{title, source: "user"}` event and the
thread's new title, so a listing that says the title has the event in the log. AG-UI says it as a
`STATE_SNAPSHOT`, because the title is a member of `snapshot.thread`, and has no frame of its own:
