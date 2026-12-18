# Keys and tests

**Keys.** `<prefix>rl:{<key>}` is a hash with `tokens` and `ms` (the caller's millisecond of the last take), `EXPIRE` 120 s after each take. The braces are a hash tag. A charge is one `EVAL` ([`CHARGE`](../src/lib.rs)) of that one key. A charge is a take of one or more tokens, a bounded debt or a refund. It is atomic and on a cluster runs on one slot. The refill uses the caller's clock, `LEAST(capacity, tokens + elapsed * refill / 60000)`, as the other two adapters do.

**Tests:** `tests/conformance.rs` runs the shared cases, a check of the key's time to live and a refused connection. They are skipped unless `ORCH_TEST_REDIS_URL` is set; the `test` job of `.github/workflows/orchestrator.yml` runs a Redis service and sets it.
