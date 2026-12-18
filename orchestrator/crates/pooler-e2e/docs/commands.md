# The commands

| Command | Call | Asserts |
|---|---|---|
| `me` | `getMe` | `user` is `dev@example.com`; `roles` holds `user` |
| `run AGENT THREAD RUN MESSAGE TEXT` | `runAgent` | the stream holds `RUN_FINISHED` before it ends (60 s at most) and no `RUN_ERROR` |
| `state THREAD` | `getThread` | prints the state |
| `rename THREAD TITLE` | `patchThread` | the answer carries the new title |
| `title THREAD` | `getThread` | prints the title |
| `list THREAD TITLE` | `listThreads` | the list holds the thread with the title |
| `export THREAD TEXT` | `exportThread` | the document holds the text as a string (a stream of file frames, ADR 0133) |
