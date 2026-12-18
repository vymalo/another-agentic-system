# Thread tools: the adam-rs side of `person`

Part of [rules of the `person` member](person-rules.md).

- **The adam-rs side** landed as adam-rs #116 (`ddef35e`, in the pin since 2026-10-18).
  - `vymalo_inbound` reads the member into the context key `vymalo.person` of every message carrying the grant. It is `null` when missing or malformed: an entry over 16 KiB, 128 KiB together or more than 4096 entries is malformed (fail closed).
  - The coder then hears only those words from the newest message with the key, never the ask's text or the asking model's answers. Without them nothing is named and `request_repository` refuses.
  - A child run does not inherit the key.

Tested:

- the bounds in the core (order, blanks, the cut, the oldest dropped whole and counted, `Debug` without the text, a `main` grant carrying it inconsistent).
- the dispatcher sends a two-job thread's person messages, the steered one included, and nothing of the agent's.
- the adapter writes the member only on an ask and `omitted` only above 0, and no log line holds the words (`crates/e2e/tests/ask_agent.rs`, both stores).
