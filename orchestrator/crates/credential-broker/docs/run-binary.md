# Run leases: the binary

When `server.internal` is set and the process serves routes, `boot` binds that listener and mounts `orch_credential_broker::router` on it. `RunLeaseBroker::new(PgRunBindings, NoCredentials)` and `SharedTokens`, the three routes and nothing else, as a second control-plane component drained by SIGTERM. `NoCredentials` answers `Unavailable` for every model. The orchestrator holds no model key (ADR 0123), so the route lends none until a payer supplies one. Tests. `tests/run_routes.rs`. The binary's `tests/internal.rs`.
