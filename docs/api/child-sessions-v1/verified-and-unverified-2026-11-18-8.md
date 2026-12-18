# A2A extension: child sessions (v1): Verified and unverified (2026-11-18), part 8

Part 8 of [A2A extension: child sessions (v1): Verified and unverified (2026-11-18)](verified-and-unverified-2026-11-18.md).

The orchestrator's reader ignores it: it reads the members it knows (`crates/a2a-mapping/src/child_sessions.rs`, `read`). So a session that carries a `config` is read as before, and nothing shows it to the person yet.
- *Verified 2026-11-19* by reading adam-rs at `9aeb53a` (`crates/adam-a2a-runtime/src/child_sessions.rs`: `parse_start`, `start_session`, `message_to_session`, `working_words`; `docs/reference/a2a-server.md` "Child sessions"). The three refusals and their words as above; a round that only closes a session is not counted. A person's start and round ids derive from `messageId`, so a resend finds the same session or round. adam-rs #181 (`60579fd`). A person's round is reported to the parent's model without the person's text.
