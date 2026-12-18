# Run leases: the binary

When `server.internal` is set and the process serves routes, `boot` binds that listener and mounts `orch_credential_broker::router` on it. It serves `RunLeaseBroker::new(PgRunBindings, NoCredentials)` behind `SharedTokens`: the three routes and nothing else. It is a second control-plane component that SIGTERM drains. `NoCredentials` answers `Unavailable` for every model. The orchestrator holds no model key (ADR 0123), so the route lends none until a payer supplies one. Tests: `tests/run_routes.rs` and the binary's `tests/internal.rs`.
