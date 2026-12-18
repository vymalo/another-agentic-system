# Golden event transcripts: The event transcripts (continued)

This page is part of [Golden event transcripts](../README.md).

## The event transcripts (continued)

[`stream.feed.json`](../stream.feed.json) is not a transcript of a run: it is a log **and live text** in the order one connection
heard them (an array of `{"event": …}` as above and `{"live": {agent, messageId, offset, text, end}}`), written by hand because the
pieces and the log travel on different channels and no run can pin their interleaving (ADR 0027, MVP slice 6): the user asks,
the agent works, three pieces of the reply arrive (`Fib`, `onacci `, `in Rust.`), the log says the whole message and the
status that repeats it, and the thread is `done`.
[`reasoning-live.feed.json`](../reasoning-live.feed.json) is the same for reasoning ([ADR 0044](../../../architecture/09-architecture-decisions.md)):
the live pieces carry `"kind": "reasoning"` (absent for a reply), three of the model's reasoning arrive, the log says the whole `agent_reasoning`
(`think-3`), and then the reply's pieces and the log's message follow.

Ids and clocks are normalised: `threadId` is `<thread-id>` (the thread a fork was cut from, `data.from.threadId` of `thread_forked`, is `<parent-thread-id>`), `at` is `<timestamp>`, an agent
message's `messageId` is `<message-id>` and the task id in front of a step's id and path is `T`.

- **Producer:** `orchestrator/crates/e2e/tests/golden.rs` (`transcripts_match_docs_api_examples`)
  runs each script through the real application (the first message enters through `App`, so the log holds no
  consumer-chosen ids; the action of `a2ui` and the `verify-*` runs: the AG-UI run route), dispatcher and A2A adapter, and fails when a file
  differs. `orch-api`'s `tests/contract.rs` validates every event of every file against the contract's `Event` schema. After an intended change, regenerate and review the diff:
  `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test golden`.
- **Consumers:** `web/mock/golden.test.ts` drives every scenario through the mock server's AG-UI routes
  and requires the connect stream to be the golden `agui/<name>.agui.json` below, so the mock tells the
  same story, `a2ui` included (a surface, the question, and the action that answers it through
  `forwardedProps.a2uiAction`), the four `verify-*` scenarios (the gate, with the agent's own checks and with a
  verifier agent; the web renders their cards since MVP slice 4, and the mock plays the verifier as a subagent) and `ci` (the
  mock plays the CI reports too; the web renders the card since MVP slice 8). The web renders the AG-UI goldens, not these event logs: see the next section.
