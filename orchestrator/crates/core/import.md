# orch-core: importing a conversation

The crate's [README](README.md) has the rest of the crate.

`src/import.rs` reads a person's own export file (`read_export`) into the turns of a `thread_imported` event (`ThreadImportedData`), and `import_commit` makes the first commit of the thread. Only a `user_message` and a final `agent_message` are read, as plain text, within `MAX_IMPORT_BYTES`, `MAX_IMPORT_EVENTS`, `MAX_IMPORT_TURNS` and `MAX_IMPORT_TURN_BYTES`. `fork_history` tells an agent the turns as a fenced record. The contract is [`docs/api/thread-import-v1.md`](../../../docs/api/thread-import-v1.md).
