# Golden event transcripts: The event transcripts (continued), part 2

Part 2 of [Golden event transcripts: The event transcripts (continued)](the-event-transcripts-continued.md).

Ids and clocks are normalised: `threadId` is `<thread-id>` (the thread a fork was cut from, `data.from.threadId` of `thread_forked`, is `<parent-thread-id>`), `at` is `<timestamp>`, an agent
message's `messageId` is `<message-id>` and the task id in front of a step's id and path is `T`.

- **Producer:** `orchestrator/crates/e2e/tests/golden.rs` (`transcripts_match_docs_api_examples`)
  runs each script through the real application (the first message enters through `App`, so the log holds no
  consumer-chosen ids; the action of `a2ui` and the `verify-*` runs: the AG-UI run route), dispatcher and A2A adapter, and fails when a file
  differs. `orch-api`'s `tests/contract.rs` validates every event of every file against the contract's `Event` schema. After an intended change, regenerate and review the diff:
  `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test golden`.

Next: [part 3](the-event-transcripts-continued-3.md).
