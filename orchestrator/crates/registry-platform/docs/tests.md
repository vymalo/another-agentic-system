# Tests

Offline: an in-process registry (`axum`) over real HTTP that serves the linkset, answers conditional requests, and can be taken down, delayed, made to answer oddly, and journals every request.

- **`src/linkset.rs`, `src/freshness.rs`** (unit): the contract's example; no items is empty, not unreadable; every unreadable case; limits are refusals, not truncations; thirteen kinds of invalid item skipped; duplicate ids; malformed tags; `max-age` with `Age`, the cap, `no-store`, `no-cache`, a doubled `max-age`, a quoted comma, `stale-if-error` buying nothing, the validator.
- **The audience** (unit): the contract's item; absent and `[]` are *none* and unreported; the three published cases; 22 malformed cases are *none* with the item kept and the service reported; the edges that are in (`!`, `~`, 64 bytes, 32 values, repeats); a bad audience hides nothing else.
- **`tests/linkset_props.rs`** (proptest): the reader never panics; every listed item has a valid id (once), an `http(s)` URL with a host and no credentials, bounded title, valid tags and an audience that is never `Static`; a malformed audience is reported exactly when present and unreadable.
- **`tests/conformance.rs`**: `agent_registry_conformance!` against the real client over HTTP (`Cache-Control: no-store`), `audience_round_trips` included.

More: [`tests/platform.rs`](tests-platform.md).
