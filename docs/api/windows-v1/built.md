# Windows: what slice 3 built, and what it did not

Built: `WindowTools` in `orchestrator/crates/surface-thread-tools` (`src/window.rs`), a provider of the thread's endpoint over the `Window` port. The binary mounts it with the **fake adapter** of `orch-window` only with the Cargo feature `window-fake` (off by default, not in the shipped image). `GET /api/config` then has `windows: {"adapters": ["fake"]}`.

Proved by `crates/surface-thread-tools/tests/windows.rs` and `cargo xtask dev e2e windows`.

Where the code differs from the contract:

- **A provider, not a variant of the closed enum** (ADR 0092 decision 2): the built-in `call` takes only the application. The tools need the adapter the composition root picks.
- **`windows_off` is never answered.** With no provider the tool name is unknown (`-32602`).
- **`look` of a gone window is an answer** (`{"frame": null, "state": "closed"}`). `act` on one is `window_unknown`. `close` is `{"closed": false}`.
- **Every failure is a tool error** (`isError: true`, text `<code>: <reason>`). Arguments that do not parse are `invalid`. `unavailable` is a call over 30 seconds.
- **The fake adapter never closes a window by itself.**
- **`label` is read and dropped** (at most 200 bytes).
- **The message's tier is not read.** The access and network tiers are not in the thread token, and the orchestrator enforces neither (ADR 0061; ADR 0062 is unbuilt). A call is gated by the caller (`main`), the URL guard, the per-thread cap and the action bound.
- **No step is recorded** for a window call (ADR 0092 decision 2 asks for one).
