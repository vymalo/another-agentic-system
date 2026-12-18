# A2A extension: thread tools (v1): The message, part 15

Part 15 of [A2A extension: thread tools (v1): The message](the-message.md).

- **The adam-rs side** landed as adam-rs [#116](https://github.com/vymalo/another-adam-rs/pull/116) (`ddef35e`, merged 2026-10-17 23:52 UTC, in the pin since 2026-10-18, [ADR 0014](../../architecture/09-architecture-decisions.md)'s note of that day). The coder reads `person` in a run another agent started and applies `named.rs` to it. *Verified 2026-10-18* at `ddef35e`: `crates/adam-a2a-runtime/src/person.rs`, `bin/adam-coder/src/agent.rs` `carried_sayings`, and the *Built 2026-10-17* bullet of adam-rs ADR 0036. `vymalo_inbound` reads the member into the context key `vymalo.person` of every message that carries the grant. `null` when it is missing or malformed. An entry over 16 KiB, over 128 KiB together or more than 4096 entries counts as malformed. That fails closed, and an earlier message's words go. The key is not a protected one on purpose (a protected value is capped at 1 KiB). In such a run the coder hears **only** those words, from the newest message that carries the key. Never the ask's text or the asking model's answers to `ask_user`; without the member nothing is named and `request_repository` refuses.

Next: [part 16](the-message-16.md).
