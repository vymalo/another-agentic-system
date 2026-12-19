# orch-app: a person's own model key

This is the service behind `setMyModelKey`, `listMyModelKeyProviders`, `deleteMyModelKey` and `setMyModelKeyCap`. The crate's [README](README.md) has the rest of the crate.

A person may keep a key of a model provider with the deployment. Their own Kombis and their own chats then call the provider on it, at their own cost. The composition root builds `ModelKeyService` (`src/model_keys.rs`) over three ports and puts it in `AppConfig::model_keys`. With none, every `App::*_my_model_key*` method answers `ModelKeyRefusal::Off` (`model_keys_off`).

| Port | What it does here |
|---|---|
| `ModelKeyVault` | Holds the key. **Write only**: `write`, `destroy` a version, `delete` the path, `erase_person`. It has no read. Adapter: `orch-model-keys-openbao`. |
| `ModelKeyGateway` | The model gateway, the one reader of the key. The service asks it to `check` a version against the provider. It answers the models the key unlocks, or a class. The service also asks it to `forget` a key, to `set_cap` and to say what it `served`. |
| `ModelKeyStore` | A row per person and provider: the vault version, the state, the models, the cap and the last use. It also holds the trail (`set`, `replaced`, `refused`, `deleted`, `cap_changed`, `check_failed`, `cleanup_failed`). No key, part of one or hash is in it. Adapters: `orch-store-postgres` (migration 0088) and `orch-store-sqlite` (migration 0041). |

**Setting a key.** The service checks the provider against a closed list of the deployment, so no address is a person's to name. It checks the key's shape: 8 to 512 printable characters, no space. It writes the key to the vault and asks the gateway to check that version. On a pass it keeps the row, destroys the version it replaces and records the line. On a failure it destroys the version it wrote and answers `model_key_refused`. An earlier key keeps serving.

**One at a time.** A set, a delete and a cap of one person take the person's lock. The lock waits 30 s, then answers `model_key_busy`. It holds across replicas.

**The vault's name for a person.** The vault knows a person by an opaque id (`ModelKeyStore::vault_id`). It has 32 random hex digits, made once, and the person's row keeps it. The owner move carries the row. The person's own id never appears in a vault path.

**Limited offers.** A person may offer at most ten keys an hour (`offers_per_hour`), counting those that pass and those that fail. The trail records a failed offer as `check_failed`. The limit keeps the route from testing keys in bulk. A person over the limit gets `model_key_rate_limited` with `Retry-After`. A refused key answers `refused` or `unreachable`, never the provider's reason.

**A failed set cleans up.** The service tries three times to destroy the version it wrote. If one still stands, the service logs it without the key and writes `cleanup_failed` to the trail for an operator's sweep. If the store fails after the check, the service puts the gateway back on the earlier key.

**Erasing the account.** `erase_account` calls `ModelKeyService::erase_person`. It erases the vault for every provider in the rows, the trail and today's list. It then clears the gateway's memory and removes the rows, the trail and the vault id.

**Deleting.** The vault goes first, then the row. The gateway then forgets, even when no row exists. A key that is not there counts as a success.

**The cap.** There is none by default. A person may set one per key (`setMyModelKeyCap`). The gateway learns it first, and then the row keeps it. A replacement of the key keeps it. The gateway stops a run that would pass the day's cap.

**Own models.** The models a ready key unlocks are `own/{provider}/{model}`. `CloudAgentService` accepts one in a form only for the person whose ready key lists it. For another person's model, as for a missing key, it answers `own_key_missing`. `getCloudAgentOffer` lists a person's own models after the platform's.

**Only the owner runs it.** The gateway puts the key on a call only for a run of the key's owner. That covers their Kombis and their own chats. It never falls back to a platform model. A message from anyone but the owner to a Kombi with an own model is refused before the send (`model_key_owner_only`, `ModelKeyService::check_run`). No other key and no platform model takes its place.

**No fee, on the gateway's word.** A usage line costs nothing only when the gateway reports that it served that own model on the person's key. `ModelKeyGateway::served` carries that report, and `ModelKeyService::served_models` reads it. The person must also hold a ready key that lists the model. The usage view then leaves the line out of the allowance. The model string of a usage line comes from the agent and proves nothing. A line an agent labels `own/...` counts as platform usage (`price_month_served`, `platform_tokens`). The tokens meter counts every line.

The tests are in `tests/model_keys.rs` and `tests/cloud_agents_own_models.rs`. Two kinds of test run on `MemoryModelKeys`, the fake gateway: the isolation between people (`a_run_uses_its_own_persons_key...`) and the cap (`a_cap_stops_a_run...`). They prove the orchestrator's side of the contract. They say nothing of how the production gateway enforces it.
