# Testkit

Enable feature `testkit` to get `window_conformance!(make, expire = path)`. It writes one test per case:

- the guard's address classes through `open`, and URL length;
- the per-thread cap, also under concurrent opens;
- idempotent close, and windows scoped to a thread;
- `look` of an expired window, the action bound, and frames by reference.

`FakeWindow` passes the kit. `FakeWindow::unguarded()` exists so the guard's cases can be seen failing (`tests/fake.rs`, a `should_panic` test).

The kit does not cover that an adapter resolves names itself and judges every address. A real adapter needs its own test for that. It also leaves out the loopback exception of ADR 0092 decision 5a.

Run `cargo test -p orch-window`.
