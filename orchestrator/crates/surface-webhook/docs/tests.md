# Tests

`cargo test -p orch-surface-webhook`, no database.

- **`signature.rs`** (unit): RFC 4231 test case 2. The known-answer vector of `docs/api/webhooks.md`. The timestamp and every body byte are signed. Either of two secrets verifies, a third does not. No malformed header verifies.
- **`secrets.rs`, `wire.rs`** (unit): parsing, at most two, 32 bytes after trimming, a blank is nothing, no leak into `Debug` or an error. The refusal log warns once per window. A URL is kept only when `http(s)`. The delivery id is kept for the log only when plain.
- **`tests/github.rs`** (fixtures in `testdata/github`, synthetic, not recorded): each completed payload becomes its stored report. Other events and actions, unnamed or fork workflows and non-JSON bodies are 202 and store nothing. An unsigned delivery is never acknowledged. `ping` is 204 (401 unsigned). A redelivery or replay under any delivery id is one row. An event older than the maximum age is 202 unstored. Eight bad signatures are 401 with no row. 413 declared, chunked and at exactly 5 MiB. A stalled body is 408. Unreadable payloads are 400, nothing written. Hostile text stays text. Rotation.
- **`tests/generic.rs`** (real HTTP, in-memory store, a held clock): stored and 202. Redelivery is one row. Replay under ten delivery ids is one delivery, a later timestamp a new one. Nine refusals are 401 with no row. Skew boundaries. Rotation. 413 and 408. Malformed bodies 400. Optional and unknown members.

End to end: `orch-e2e`'s `webhook.rs`; the binary's smoke test posts a signed report to a real process.
