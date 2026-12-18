# orch-pooler-e2e

The client of step 5 of the pooler end-to-end, [`pooler-e2e.sh`](../../../deploy/chart/tests/pooler-e2e/README.md). The chat API is CrateStack RPC in CBOR ([ADR 0125](../../../docs/architecture/09-architecture-decisions.md)) and a shell cannot read CBOR. So the script calls this binary, `pooler-e2e-client`, once per call. It is a first-party client. The generated [`orch-sdk`](../sdk/README.md) with compact field keys, sending CBOR and reading the run's stream as a CBOR sequence. It never sends JSON.

A leaf over `orch-sdk`; only a test depends on it. `orch-e2e`'s `tests/pooler_client.rs` runs every command against an instance over real HTTP, so a wire or schema change shows on a pull request.

`POOLER_E2E_URL` names the orchestrator and `POOLER_E2E_TOKEN` is the person's bearer token (never printed). A command makes one call, asserts its answer, prints one line and exits 0, or prints the reason on stderr and exits 1.

The commands: [table](docs/commands.md).

**Test:** `cargo test -p orch-e2e --test pooler_client` runs each command against an in-process orchestrator and checks each assertion can fail.
