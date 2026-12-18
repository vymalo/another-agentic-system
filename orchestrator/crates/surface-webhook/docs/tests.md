# Tests

`cargo test -p orch-surface-webhook`, no database.

- **`signature.rs`** (unit): RFC 4231 test case 2; the known-answer vector of `docs/api/webhooks.md`; the timestamp and every body byte are signed; either of two secrets verifies, a third does not; no malformed header verifies.
- **`secrets.rs`, `wire.rs`** (unit): parsing, at most two, 32 bytes after trimming, a blank is nothing, no leak into `Debug` or an error; the refusal log warns once per window; a URL is kept only when `http(s)`; the delivery id is kept for the log only when plain.
- **`tests/github.rs`** (fixtures in `testdata/github`, synthetic, not recorded): each completed payload becomes its stored report; other events and actions, unnamed or fork workflows and non-JSON bodies are 202 and store nothing; an unsigned delivery is never acknowledged; `ping` is 204 (401 unsigned); a redelivery or replay under any delivery id is one row; an event older than the maximum age is 202 unstored; eight bad signatures are 401 with no row; 413 declared, chunked and at exactly 5 MiB; a stalled body is 408; unreadable payloads are 400, nothing written; hostile text stays text; rotation.
- **`tests/generic.rs`** (real HTTP, in-memory store, a held clock): stored and 202; redelivery is one row; replay under ten delivery ids is one delivery, a later timestamp a new one; nine refusals are 401 with no row; skew boundaries; rotation; 413 and 408; malformed bodies 400; optional and unknown members.

End to end: `orch-e2e`'s `webhook.rs`; the binary's smoke test posts a signed report to a real process.
