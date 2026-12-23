# orch-app: a person's own model key

This is the service behind `setMyModelKey`, `listMyModelKeyProviders`, `deleteMyModelKey` and `setMyModelKeyCap`. The crate's [README](README.md) has the rest of the crate.

**Off unless `ownKeys` is configured.** The composition root (`bin/orchestrator/src/model_keys.rs`) builds `ModelKeyService` only when the file has a top-level `ownKeys` section. The section does not depend on `cloudAgents`. Without it every deployment answers `model_keys_off`. The adapters are `orch-model-keys-openbao` (the vault) and `orch-model-keys-gateway` (the gateway).

A person may keep a key of a model provider with the deployment. Their own Kombis and their own chats then call the provider on it, at their own cost. The composition root builds `ModelKeyService` over three ports and puts it in `AppConfig::model_keys`. With none, every `App::*_my_model_key*` method answers `ModelKeyRefusal::Off` (`model_keys_off`).

| Port | What it does here |
|---|---|
| `ModelKeyVault` | Holds the key. **Write only**: `write`, `destroy` a version, `delete` the path, `erase_person`. It has no read. Adapter: `orch-model-keys-openbao`. |
| `ModelKeyGateway` | The model gateway, the one reader of the key. The service asks it to `check` a version against the provider. It answers the models the key unlocks, or a class. The service also asks it to `forget` a key or everything of a person, to `set_cap`, to say its `status` and to say what it `served`. |
| `ModelKeyStore` | A row per person and provider: the vault version, the state, the models, the cap and the last use. It also holds the trail (`offered`, `set`, `replaced`, `refused`, `deleted`, `cap_changed`, `cleanup_failed`). No key, part of one or hash is in it. Adapters: `orch-store-postgres` (migration 0088) and `orch-store-sqlite` (migration 0041). |

**Setting a key.** The service checks the provider against a closed list of the deployment, so no address is a person's to name. It checks the key's shape: 8 to 512 printable characters, no space. It writes the key to the vault and asks the gateway to check that version. On a pass it keeps the row, destroys the version it replaces and records the line. On a failure it destroys the version it wrote and answers `model_key_refused`. An earlier key keeps serving.

**One at a time.** A set, a delete and a cap of one person take the person's lock. The lock waits 5 s, then answers `model_key_busy`. In Postgres it is a lease row, not a database lock, so no pooled connection sits idle while the vault and the gateway answer. It holds across replicas.

**The vault's name for a person.** The vault knows a person by an opaque id (`ModelKeyStore::vault_id`). It has 32 random hex digits, made once, and the person's row keeps it. The owner move carries the row. The person's own id never appears in a vault path.

**Limited offers.** A person may offer at most ten keys an hour (`offers_per_hour`), counting those that pass and those that fail. The service writes an `offered` line to the trail first. It does so before it calls the vault or the provider. A person who hangs up cannot offer for free. It reads the count before it takes the lock and again after. The limit keeps the route from testing keys in bulk. A person over the limit gets `model_key_rate_limited` with `Retry-After`. A refused key answers `refused` or `unreachable`, never the provider's reason.

**A failed set cleans up.** The service tries three times to destroy the version it wrote. If one still stands, the service logs it without the key and writes `cleanup_failed` to the trail for an operator's sweep. If the store fails after the check, the service puts the gateway back on the earlier key.

**Erasing the account.** `erase_account` calls `ModelKeyService::erase_person` with the other outside revocations, before any of the person's content goes. A vault that is down stops the erase with a retryable error and leaves the rows, so the retry finds them. A person who never had a key costs no call to the vault or the gateway. The call erases the vault for every provider in the rows, the trail and today's list. It then asks the gateway to forget everything of the person, and only then removes the rows, the trail and the vault id. A gateway that is down stops the erase with a retryable error, so nothing is left behind.

**The status.** Each time a person lists their keys, the service asks the gateway for its `status`. A key the provider refused becomes `refused` and writes a `refused` line to the trail. A later last use is kept, an earlier one is ignored. A gateway that does not answer, or a change in progress, leaves the stored rows as they are, so the list never fails. A `ready` row the gateway no longer lists is checked once more with the version the row holds.

**A lease that runs out.** The person's lock is a lease of 60 s in Postgres. Each write that follows a call to the vault or the gateway names the lease. These are the row of a set, a state, a last use, a cap and a delete. The store applies the write, in the same statement, only while the lease is the caller's and has not ended. A delete that took the lock after a slow set's lease ran out wins: the set writes nothing and answers `model_key_busy`. A list stops asking the gateway when less than 30 s of the lease is left. A store whose lock is a lock of one process (SQLite, memory) cannot run out.

**A gateway put back.** A check that did not answer may have been stored by the gateway. The gateway refuses a version below the one it holds. So the orchestrator makes it `forget` the provider. That drops the cap and keeps the day's token count. Only the forget of everything of a person drops the count. Then it checks the earlier version again, with the earlier cap. A gateway that is gone for both calls leaves the debt below.

**A debt on the trail.** A debt is a `cleanup_failed` line with an id of its own. A set writes its line before it asks the vault. A change clears only the line it wrote, and the lines it read when it began, and only when it has paid them. A refused set clears its own line and no other. The clear names the lease and is one statement in the store, so a change that outlived its lease clears nothing. A set whose lease ended writes a new line, so a debt remains. A change that dies half-way leaves its line, so does a gateway that goes away in the middle of one.

**Paying a debt.** A person's next list pays each provider's debt once, and only while the list holds the lease. Each call to the vault or the gateway starts only with 30 seconds of lease left. The vault's timeout (10 seconds at most) cuts each call. For a row, the gateway checks the row's version first. Only a gateway that answers `stale` is made to `forget` and is checked again. So a working old key is never stopped.

Then one destroy names the versions in a window of 64 below the newest, the row's own left out. That covers the old key, the ones below the row's and the strays. The window keeps the request small after many replacements. Older versions went with the change that made the row, or with the vault's `max_versions` (10 by default; keep it at 64 or less). The strays are counted from one minute before the row was set, so a clock a little behind hides none. More offers than the window leave the debt. A destroy that fails ends the payment.

A set retries a failed destroy only while it holds the lease. The vault numbers a new key from 1 after a delete, and a late retry could destroy it. A payment tried in the last ten minutes is not tried again, unless a newer debt line arrived. The list's time decides, in the process that tried it. With no row, the vault path goes and the gateway forgets.

**A list that stops waiting.** The list does its vault and gateway work as one task per person at a time. It waits 5 seconds for it and answers from the rows. The task goes on and keeps the lease until it ends, so no other change acts while a call it began may still land. A list that finds the person's task running asks nothing. If the process stops, the task stops with it, and the lease ends by itself within a minute.

**A delete owes first.** A delete writes its debt, then removes the row, then deletes the vault path and tells the gateway. A vault delete whose answer was lost, or a vault that is down, leaves no `ready` row over a key that is gone. The cost: until the next list pays the debt, the person's list shows the key as `none` while it waits for clean-up. A delete clears its line, and the lines it read, only when the vault and the gateway both answered.

**A provider dropped.** A provider no longer in the deployment's list shows as `off` in the person's list, offers no model, and may be deleted.

**Deleting.** The vault goes first, then the row. The gateway then forgets, even when no row exists. A key that is not there counts as a success.

**The cap.** There is none by default. A person may set one per key (`setMyModelKeyCap`). The gateway learns it first, and then the row keeps it. A replacement of the key keeps it. The gateway stops a run that would pass the day's cap.

**Own models.** The models a ready key unlocks are `own.{provider}.{slug}`. The gateway mints this chat name and the orchestrator keeps it as it came. The provider's exact model id and a label sit beside it. `CloudAgentService` accepts one in a form only for the person whose ready key lists it. For another person's model, as for a missing key, it answers `own_key_missing`. `getCloudAgentOffer` lists a person's own models after the platform's.

**Only the owner runs it.** The gateway puts the key on a call only for a run of the key's owner. That covers their Kombis and their own chats. It never falls back to a platform model. Every run of a person on an agent comes through `ensure_own_agent_on`. That covers a thread made, a message sent, a helper session, a fork, an import, a hook's run and a schedule's. That function refuses a run on a Kombi with an own model when the run's person is not the Kombi's owner (`model_key_owner_only`, `ModelKeyService::check_run`). The owner comes from the Kombi's row, found by its id. No other key and no platform model takes its place.

**No fee, on the gateway's word, up to what it served.** The gateway reports the tokens it served on the person's key, per own model and per month. `ModelKeyGateway::served` carries the report. `ModelKeyService::served_models` reads it for the month the usage view asks. The usage view (`price_month_served`) charges nothing for those tokens, and only for a model that a ready key of the person lists. It prices the rest of a line as platform usage, in proportion. The model string of a usage line comes from the agent and proves nothing. A line an agent labels `own.…` is a platform line beyond what the gateway served. `platform_tokens` gives the platform's share of a month the same way. The tokens meter that enforces the allowance counts every token, served on a key or not. No meter reads the gateway's report yet.

The tests are in `tests/model_keys.rs` and `tests/cloud_agents_own_models.rs`. Two kinds of test run on `MemoryModelKeys`, the fake gateway: the isolation between people (`a_run_uses_its_own_persons_key...`) and the cap (`a_cap_stops_a_run...`). They prove the orchestrator's side of the contract. They say nothing of how the production gateway enforces it.
