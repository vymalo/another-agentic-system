# Tests

Offline. An in-process registry (`axum`) over real HTTP that serves the linkset, answers conditional requests. Can be taken down, delayed, made to answer oddly, and journals every request.

- **`src/linkset.rs`, `src/freshness.rs`** (unit): the contract's example. No items is empty, not unreadable. Every unreadable case. Limits are refusals, not truncations. Thirteen kinds of invalid item skipped. Duplicate ids. Malformed tags. `max-age` with `Age`, the cap, `no-store`, `no-cache`, a doubled `max-age`, a quoted comma, `stale-if-error` buying nothing, the validator.
- **The audience** (unit): the contract's item. Absent and `[]` are *none* and unreported. The three published cases. 22 malformed cases are *none* with the item kept and the service reported. The edges that are in (`!`, `~`, 64 bytes, 32 values, repeats). A bad audience hides nothing else.
- **`tests/linkset_props.rs`** (proptest). The reader never panics. Every listed item has a valid id (once) and an `http(s)` URL with a host and no credentials. It has a bounded title and valid tags, and its audience is never `Static`. A malformed audience is reported exactly when present and unreadable.
- **`tests/conformance.rs`**: `agent_registry_conformance!` against the real client over HTTP (`Cache-Control: no-store`), `audience_round_trips` included.

More: [`tests/platform.rs`](tests-platform.md).
