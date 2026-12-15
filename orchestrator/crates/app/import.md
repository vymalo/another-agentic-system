# orch-app: importing a conversation

The crate's [README](README.md) has the rest of the crate.

`App::import_thread` serves `importThread`: the checks of making a thread, then one `thread_imported` event in a thread that is `done`. The dispatcher tells the agent of its first message the imported turns as it tells a fork's agent the copied ones. The contract is [`docs/api/thread-import-v1.md`](../../../docs/api/thread-import-v1.md). The tests are in `crates/api/tests/thread_import.rs` and `crates/e2e/tests/followup.rs`.
