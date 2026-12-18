# Signed turns: checked in adam-rs

Part of [signed turns (v1)](../signed-turns-v1.md).

**Checked in adam-rs** (`origin/main` `6fe56423`): the URI, header, payload, chain (`adam-chain/v1`, `chain.rs`) and `cnv` are in `docs/decisions/0068-adam-signs-its-own-history.md`, `crates/adam-core/src/turn/form.rs` and `chain.rs`. The key set's JWKS form is `key_set.rs`. The task id is the run id (`backend.rs:52`).

- Built: slices T1, T2a (`08fe47f3`, #447) and T3a-1 to T3a-3.
- Not built: T2 is incomplete. No host passes turn keys except the ephemeral key of `crates/adam-runtime/src/worker.rs:2011`, so the scenario depends on T2 too. T3b (the journal's signature) and T4 are not built. A search of that revision for the URI finds only the ADR's text.

**Not checked:** the member names of `metadata[URI]` beyond adam's own (the `statement` and `source` members are this page's proposals to adam). Whether the rows include a person's rows. Whether a task's message carries the whole re-signed transcript. Which subject adam sees on a fork, and so whether a person's thread rows verify there. The size the rows add to a long task.
