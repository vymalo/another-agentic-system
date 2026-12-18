# orch-cell

State that code with no `await` changes in place, with no lock of `std`'s (ADR 0115). The rule is `tokio::sync` and nothing else for synchronisation: no `std::sync` `Mutex`, `RwLock`, `Condvar`, `Barrier`, `Once`, `OnceLock`, `LazyLock` or `mpsc`, no `parking_lot`, `once_cell::sync` or `lazy_static`. An awaited `tokio::sync::Mutex` is the lock where the caller is async. Where it is not (a `Drop`, a callback, a plain getter, a non-async port method, an in-memory fake), a `Cell` is the state.

```rust
let seen = orch_cell::Cell::new(Vec::<String>::new());
seen.with(|v| v.push("a".to_owned())); // from any thread, no await
assert_eq!(seen.get(), vec!["a".to_owned()]);
```

| Method | What |
|---|---|
| `Cell::new(value)` | a cell holding `value` (`Default` too) |
| `with(\|state\| ...)` | runs the closure on the state in place, returns its result (`watch::Sender::send_modify`) |
| `read(\|state\| ...)` | the same, read only (`borrow`) |
| `get()`, `set(value)`, `replace(value)`, `take()` | a copy (`T: Clone`); replace; replace returning the old; take leaving the default |
| `get_or_init(&once_cell, \|\| value)` | `OnceCell::get_or_init` with no `await`: `init` runs at most once |
| `OnceCell` | `tokio::sync::OnceCell` re-exported for a `static` (`OnceCell::const_new()`) |

More: [rules](docs/rules.md). Tests: `cargo test -p orch-cell`.
