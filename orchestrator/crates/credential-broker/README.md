# orch-credential-broker

The one implementation of `orch_ports::CredentialBroker` ([ADR 0046](../../../docs/architecture/09-architecture-decisions.md), amendment of 2026-10-11). It keeps the credentials of a person's own MCP servers in a `SecretStore`. It runs the OAuth work (discovery, PKCE `S256`, the `resource` parameter, client registration, refresh). It lends a short, fresh `CredentialLease` for one call. It is generic over `S: SecretStore`, `D: UserToolServerStore` and `C: Clock` (`SystemClock` by default). Builds its own HTTP client, **every URL of which goes through the egress guard** (`orch_ports::EgressPolicy`).

**In the binary:** the composition root builds a `Broker<PgSecretStore, PgUserToolServers>` when `userToolServers.enabled` and the file has `secrets`. It uses the egress policy, the system clock and a `BrokerConfig` from `userToolServers.oauth.clientName` and `clientMetadataUrl`. Without `secrets` it uses `orch_ports::NoBroker`, which refuses every call. The authorize route and OAuth callback use `begin_oauth`, `complete_oauth` and `revoke`. No relay uses it yet.

No configuration, environment variable or feature here. Dependencies among ours: `orch-core` and `orch-ports`; `axum` serves the run routes.

- [API](docs/api.md), [settings](docs/settings.md)
- [Egress guard](docs/egress.md)
- Run leases (ADR 0084): [the orchestrator's client](docs/run-client.md), [the routes](docs/run-routes.md), [account id](docs/run-account.md), [refusals](docs/run-refusals.md), [callers](docs/run-callers.md), [the binary](docs/run-binary.md)
