# orch-embed

The orchestrator embedded in an application as a library. It has the same core, ports and dispatcher as the server. A thread's log is in SQLite on the device, and there is no HTTP server (ADR 0076 decision 4).

It is a composition root and wires `orch_app::App` and [`orch_app::Dispatcher`](../app/README.md) to [`orch-store-sqlite`](../store-sqlite/README.md) and the adapters a local application has. It offers the chat API's operations and the AG-UI projection as Rust calls, and the AG-UI events are [`orch_agui_projection::Projector`](../agui-projection/README.md)'s fold of the log.

`bin/orchestrator` stays the server's root and does not depend on this crate. The direction is one way: this crate knows `orch-app`, `orch-ports`, `orch-core`, `orch-store-sqlite` and the two pure AG-UI crates; none knows it. A thread on the device is read and written through this root only; it is not shared with a deployment (ADR 0076 decision 6). Dropping an `Embedded` cancels the dispatcher; a second process on the file is refused (`already_open`).

- [Ports it chooses](docs/ports.md)
- [API at a glance](docs/api.md)
- [Parts and files](docs/parts-pick.md), [the model pick](docs/pick.md)
- [Examples](docs/examples.md), [CI](docs/ci.md)
- [The chat contract](docs/chat-contract.md)

Not here: the engine client is [`orch-agent-adam`](../agent-adam/embedded.md) (ADR 0076 E4). The application supplies its own `ArtifactStore`, `SecretStore` and `PersonFiles` adapters through `EmbedPorts` (`tests/ports.rs` proves the supplied model is the one asked).
