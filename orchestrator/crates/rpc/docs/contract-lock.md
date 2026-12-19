# The contract lock

A client sends, with every call, the digest of the contract it was built with, and the server answers `415` to a digest it does not hold. The digest of a call covers every type reachable from it, so a field added later to `Thread` changes `listThreads`, `getThread` and every other call that takes or returns one. Without the lock, each release that adds a field refuses every installed app on those calls until the person updates the app.

`schema/chat.contracts.lock` and `schema/public.contracts.lock` record, as **generations**, the contract of each release that served a procedure. The macros read them (`contracts = ...` in `src/lib.rs`), and the server accepts, per procedure, the current digest and the recorded older ones that are still compatible. The answer to an older client is in that client's own shape: the key tables of every recorded contract are embedded, so a `Thread` that carries `main` or `team` is sent to an app that does not know them without those members, numbered as that app numbers them (`tests/contract_lock.rs` proves it, with the contract the app was built with).

## When a generation is recorded

- **Every change to a schema** records one. `tests/contract_lock.rs` (`the_chat_schema_is_in_its_lock`, `the_public_schema_is_in_its_lock`) fails when a schema file is not in its lock, and says how to record it; CI runs it with the workspace tests. A compatible change (a field added) is recorded with `ORCH_UPDATE_CONTRACT_LOCK=<YYYY-MM-DD> cargo test -p orch-rpc --test contract_lock`, and the lock files are committed with the change. The lock is never edited by hand: the macros recompute every stored contract's digest and refuse a hand edit.
- **A past release is recorded by its tag**, for a release that shipped before the lock or whose generation was lost: `ORCH_RECORD_RELEASE=v0.48.1,v0.49.0 cargo test -p orch-rpc --test contract_lock record_released_contracts -- --ignored --nocapture`. It reads the tag's own schema files with `git` (so the tag must be fetched), uses the tag's date, and puts the generation where its date belongs. A release whose contract is already recorded only adds its name to the note.
- **An incompatible change** (a field removed, a type changed) does not get that far: the build fails and names the procedure and the reason. The way to ship it is to stop accepting that procedure's older clients on purpose (`cratestack contract prune --op <procedure>`), which is a decision about installed apps, not a formality. When the generator records a past release it applies the same rule: a procedure the current schema already broke is left out of that generation, printed, and stays refused for that release only; the other procedures stay.

## What happens if it is forgotten

The schema test is red in CI. If it is bypassed, the release ships with a digest nobody recorded, and the next release refuses every installed app of that one on each call the change reaches, with `415`, until the app is updated: this is what happened to the app of the release before `v0.49.0`, which is why the lock exists. A generation that was never recorded can still be recorded afterwards from its tag, as above, as long as the tag exists.

`every_released_contract_is_still_accepted` is the second guard: every procedure of every recorded generation must be in the table the compiled server holds, so a build without the `contracts = ...` argument, or with a lock that is not read, names each procedure that would be refused.

## Cost

The lock files hold each distinct procedure contract once, so a procedure that did not change between two releases costs nothing in the second generation. The server embeds the key tables of the recorded contracts (`KEY_TABLES`); `cargo test -p orch-rpc --test contract_lock -- --nocapture` prints their size.
