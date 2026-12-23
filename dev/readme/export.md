# Share a chat with a developer

Part of [Local development](../README.md). When a thread goes wrong, send the developer the whole thread as one file. **Export JSON** in the thread's options menu (`…` in the top bar) downloads `thread-<id>.json`. From a terminal:

```sh
cargo xtask dev export-thread <thread-id>              # writes thread-<id>.json here; the id is in the address bar, /threads/<id>
cargo xtask dev export-thread <thread-id> chat.json    # or name the file ("-" is stdout)
```

It is the answer of the `exportThread` procedure ([`files.cstack`](../../orchestrator/schema/chat/files.cstack); ADR 0133 removed the plain route). It is a stream of file frames the command joins into one versioned document (`format` `another-agentic-system/thread-export`, `version` 1). The document holds the thread, its **full job** (gate, attempt, pushed commit, check results), the agent binding, and **every event of the log in order**.

**Read it before you send it:** it holds what you and the agents wrote, and your e-mail as the author. It never holds an orchestrator credential, but a person can paste anything into a chat. Only the thread's owner can export it (another identity gets a 404). `cargo xtask dev e2e coder` and `cargo xtask dev e2e verify` export and check theirs.
