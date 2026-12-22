# orch-ports: a person's own model key

Three ports, one per kind of work. The service that uses them is [`ModelKeyService`](../app/model-keys.md).

| Port | Kind of work | Rule |
|---|---|---|
| `ModelKeyVault` | Holds the key, by the person's opaque vault id. | **Write only.** `write` makes a new version. `destroy` removes one version. `delete` removes every version. `erase_person` removes every provider named. |
| `ModelKeyGateway` | The model gateway, the one reader of the key. | `check` tests a version against the provider and answers the models, or a class. `forget` drops a key. `set_cap` sets the cap. `served` gives the tokens it served on the person's key, per own model and month. That is the one fact that prices tokens at zero. |
| `ModelKeyStore` | A row per person and provider, and the trail. | Every method names the owner. `lock` allows one set or delete of a person at a time. `vault_id` gives the opaque id the vault knows the person by. No row, event, error or `Debug` holds a key, part of one or a hash. |

The in-memory adapters (`memory::MemoryModelKeyStore`, `memory::MemoryModelKeys`) are the fakes for tests above the ports. `MemoryModelKeys` is the vault and the gateway over one state.

It also plays the gateway's duties. A call on an `own.` model uses the key of the run's person and no one else's. Another person gets `model_not_found`, and nothing falls back to a platform model. The call also stops before the day passes the cap. These duties are a specification. They show the orchestrator's side of the contract and prove nothing about the production gateway.

The store's conformance cases are `testkit::model_keys`. The macro `model_key_store_conformance!` runs them.
