# orch-secrets-pg

The default adapters of the orchestrator's sealed secrets, in its own Postgres ([ADR 0046](../../../docs/architecture/09-architecture-decisions.md), amendments of 2026-10-11 and 2026-10-14):

- [`SecretStore`](../ports/README.md): the opaque material of a person's credentials.
- [`VaultStore`](../ports/README.md): a person's named secrets, with versions ([ADR 0083](../../../docs/architecture/09-architecture-decisions.md), amendment of 2026-11-21).

Both are sealed with AES-256-GCM: the database holds ciphertext, and the key is in the configuration, by reference.

Where it sits and what it depends on: [where it sits](docs/where.md).

- [The tables](docs/tables.md) and [the history table](docs/history.md)
- [The vault](docs/vault.md), [writes](docs/vault-writes.md)
- [The envelope](docs/envelope.md), [seal limit](docs/seal-limit.md)
