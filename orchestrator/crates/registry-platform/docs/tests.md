# Tests

All tests run offline against an in-process `axum` registry over real HTTP. It serves the linkset, answers conditional requests, and can be taken down, delayed or made to answer oddly. It journals every request.

- **`src/linkset.rs` and `src/freshness.rs`** (unit) check the contract's example, every unreadable case and the limits. Invalid items are skipped, duplicate ids resolve, and malformed tags are dropped. Cache headers are read for `max-age` with `Age`, the cap, `no-store`, `no-cache` and the validator.
- **The audience** (unit) checks the contract's item. An absent or empty audience is *none* and unreported. Twenty-two malformed cases are *none*, keep the item and report the service. A bad audience hides nothing else.
- **`tests/linkset_props.rs`** (proptest) checks that the reader never panics and that every listed item is valid.
- **`tests/conformance.rs`** runs `agent_registry_conformance!` against the real client.
- **`tests/platform.rs`**: [the platform client](tests-platform.md).
