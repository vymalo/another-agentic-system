# orch-ports: a person's own model key

Three ports, one per kind of work. The service that uses them is [`ModelKeyService`](../app/model-keys.md).

| Port | Kind of work | Rule |
|---|---|---|
| `ModelKeyVault` | Holds the key. | **Write only.** `write` (a new version), `destroy` (one version), `delete` (every version). There is no read, so no caller and no adapter behind the port can read a key back. |
| `ModelKeyGateway` | The model gateway, the one reader of the key. | `check` a version against the provider (the models, or a class: `auth`, `quota`, `unreachable`), `forget` a key, `set_cap`. It carries no key. |
| `ModelKeyStore` | A row per person and provider, and the trail. | Every method names the owner. No key, no part of one and no hash is in a row, an event, an error or a `Debug`. |

The in-memory adapters (`memory::MemoryModelKeyStore`, `memory::MemoryModelKeys`) are the fakes of the tests above the ports. `MemoryModelKeys` is the vault and the gateway over one state, and it keeps the gateway's duties: a call on an `own/` model uses the key of the run's person and no one else's (`model_not_found` for another person, no fallback to a platform model), and stops at the day's cap. The store's conformance cases are `testkit::model_keys`, run by `model_key_store_conformance!`.
