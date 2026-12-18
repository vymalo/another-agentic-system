# The `account`, `chat` and `catalog` sections

## `account` (ADR 0098)

`account.erase` has three keys. The section is off when absent. `keepDays` is 1 to 36500, default 90 (`0` is not a value). `identityNote` is text of at most 500 characters. `pseudonymKeyEnv` is the name of the variable holding the pseudonym key, at least 32 characters. The key is read with the secrets and is in no `Debug`. It is a name, not a `SecretRef`, so it is not among the secrets the contract counts. Tests: `tests/account.rs`.

## `chat` (ADR 0128, [`config`](../../../../docs/api/config/agents.md))

`chat.parts` is `true` by default. `false` refuses a run that names a message's parts, with `parts_unavailable`. `tests/config.rs` holds the default and the closed shape.

## `catalog` (ADR 0117, [`config`](../../../../docs/api/config/agents/steps-asks-models-tasks-ui-8.md#catalog))

`Catalog`, `CatalogApi` and `CatalogLink` hold the origin, the APIs, other catalogues and the cache age of `/.well-known/api-catalog`. This crate holds the shape. The rules that read a link (an operator path, credentials, a fragment) are `orch-api`'s, run by the binary at start.
