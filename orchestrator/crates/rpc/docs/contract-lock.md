# The contract lock

A client sends the digest of its contract with every call. The server answers `415` to a digest it does not hold.

The digest of a call covers every type the call can reach. A field added to `Thread` therefore changes `listThreads`, `getThread` and more. Without the lock, each release that adds a field refuses every installed app on those calls until the person updates the app.

`schema/chat.contracts.lock` and `schema/public.contracts.lock` record **generations**. A generation is the contract of one release. The macros read them (`contracts = ...` in `src/lib.rs`). The server accepts, per procedure, the current digest and the recorded older ones that are still compatible.

An older app also reads the answer. The server embeds the key tables of every recorded contract. A `Thread` that carries `main` or `team` reaches an app that does not know them without those members. The members it keeps are numbered as that app numbers them. `tests/contract_lock.rs` proves it with the contract the app was built with.

## When a generation is recorded

- **Every change to a schema records one.** `the_chat_schema_is_in_its_lock` and `the_public_schema_is_in_its_lock` fail when a schema is not in its lock. CI runs them with the workspace tests. The failure says how to record the change. For a compatible change, such as a field added, run `ORCH_UPDATE_CONTRACT_LOCK=<YYYY-MM-DD> cargo test -p orch-rpc --test contract_lock`. Commit the lock files with the change. Never edit a lock by hand: the macros recompute every stored digest and refuse a hand edit.
- **A past release is recorded by its tag.** Use this for a release that shipped before the lock, or whose generation was lost. Run `ORCH_RECORD_RELEASE=v0.48.1,v0.49.0 cargo test -p orch-rpc --test contract_lock record_released_contracts -- --ignored --nocapture`. It reads the tag's own schema files with `git`, so fetch the tag first. It uses the tag's date and puts the generation where that date belongs. A release whose contract is already recorded only adds its name to the note.
- **An incompatible change stops the build.** Removing a field or changing a type is a compile error that names the procedure and the reason. To ship it, stop accepting that procedure's older clients on purpose, with `cratestack contract prune --op <procedure>`. That is a decision about installed apps. The generator applies the same rule to a past release. A procedure that the current schema already broke is left out of that generation and printed. Older clients stay refused on that procedure only, and the other procedures stay.

## What happens if it is forgotten

The schema test is red in CI. If someone bypasses it, the release ships a digest nobody recorded. The next release then refuses every installed app of that release, with `415`, on each call the change reaches. This is why the lock exists.

A generation that was never recorded can be recorded later from its tag, as above, while the tag exists.

`every_released_contract_is_still_accepted` is the second guard. Every procedure of every recorded generation must be in the table of the compiled server. A build without `contracts = ...`, or with a lock that is not read, fails and names each procedure it would refuse.

## Cost

The lock holds each distinct procedure contract once. A procedure that did not change between two releases costs nothing in the second generation. The server embeds the key tables of the recorded contracts as `KEY_TABLES`. Run `cargo test -p orch-rpc --test contract_lock -- --nocapture` to print their size.
