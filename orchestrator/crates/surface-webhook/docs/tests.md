# Tests

Run `cargo test -p orch-surface-webhook`. No database is needed.

**Unit tests**

- `signature.rs` checks RFC 4231 test case 2 and the known-answer vector of `docs/api/webhooks.md`. The timestamp and every body byte are signed. Either of two secrets verifies and a third does not.
- `secrets.rs` and `wire.rs` check secret parsing, that nothing leaks into `Debug` or an error, and that the refusal log warns once per window.

**`tests/github.rs`** uses the synthetic fixtures in `testdata/github`.

- Each completed payload becomes its stored report.
- Other events, unnamed or fork workflows and non-JSON bodies answer 202 and store nothing.
- A redelivery or replay is one row, whatever its delivery id.
- A bad signature, an unsigned delivery, an oversized body (413) or a stalled one (408) writes nothing.
- Secret rotation works.

**`tests/generic.rs`** runs over real HTTP with an in-memory store and a held clock. It covers the stored report, redelivery, replay, nine refusals, the skew window, rotation, 413 and 408, and malformed bodies.

End to end, `orch-e2e`'s `webhook.rs` and the binary's smoke test post a signed report to a real process.
