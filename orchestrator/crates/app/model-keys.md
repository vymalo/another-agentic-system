# orch-app: a person's own model key

The service behind `setMyModelKey`, `listMyModelKeyProviders`, `deleteMyModelKey` and `setMyModelKeyCap`. The crate's [README](README.md) has the rest of the crate.

A person may keep a key of a model provider with the deployment, so that their own Kombis and their own chats call the provider on it, at their own cost. `ModelKeyService` (`src/model_keys.rs`) is built at the composition root over three ports and put in `AppConfig::model_keys`. With none, every `App::*_my_model_key*` method answers `ModelKeyRefusal::Off` (`model_keys_off`).

| Port | What it does here |
|---|---|
| `ModelKeyVault` | Holds the key. **Write only**: `write`, `destroy` a version, `delete` the path. It has no read. Adapter: `orch-model-keys-openbao`. |
| `ModelKeyGateway` | The model gateway, the one reader of the key. The service asks it to `check` a version against the provider (it answers the models the key unlocks, or a class: `auth`, `quota`, `unreachable`), to `forget` a key and to `set_cap`. |
| `ModelKeyStore` | A row per person and provider (the vault version, the state, the models, the cap, the last use) and the trail (`set`, `replaced`, `refused`, `deleted`, `cap_changed`). No key, no part of one and no hash. Adapters: `orch-store-postgres` (migration 0087), `orch-store-sqlite` (migration 0040). |

**Setting a key.** The service checks the provider (a closed list of the deployment, so no address is a person's to name) and the key's shape (8 to 512 printable characters, no space), writes the key to the vault, asks the gateway to check that version, and on a pass keeps the row, destroys the version it replaces and records the line. On a failure it destroys the version it wrote and answers `model_key_refused` with the class; an earlier key keeps serving.

**Deleting.** The vault first (every version and the metadata), then the row, then the gateway forgets. A key that is not there is a success.

**The cap.** There is none by default. A person may set one per key (`setMyModelKeyCap`): the gateway learns it first, then the row keeps it, and a replacement of the key keeps it. The gateway stops a run that would go past the day's cap.

**Own models.** The models a ready key unlocks are `own/{provider}/{model}`. `CloudAgentService` accepts one in a form only for the person whose ready key lists it (`own_key_missing` otherwise, for another person's model as for a missing key), and `getCloudAgentOffer` lists a person's own models after the platform's. The gateway puts the key on a call only for a run of the key's owner, for their Kombis and their own chats, and never falls back to a platform model.

**No fee.** A usage line whose model is an `own/` id is priced at zero, not as unpriced (`orch_core::price_month`), and its tokens are not the platform's allowance (`orch_core::platform_tokens`, which the tokens meter uses). The gateway meters the tokens, so the person sees them.

The tests are in `tests/model_keys.rs` and `tests/cloud_agents_own_models.rs`; the layers below have their own (`orch-ports` conformance, `orch-model-keys-openbao`, the stores), and `orch-api` has `tests/model_keys.rs`.
