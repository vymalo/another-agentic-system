# Tests and status

`tests/client.rs` needs no server: a CA bundle is accepted or refused, and no error or `Debug` holds the token. `tests/conformance.rs` runs `secret_store_conformance!`, skipped unless `ORCH_TEST_OPENBAO_URL` is set (`ORCH_TEST_OPENBAO_TOKEN`, default `dev-only-token`). Start a dev server with `docker compose --profile openbao up -d --wait openbao`. CI starts one as a service of the `orchestrator.yml` Postgres job.

**Status: unverified.** The crate compiles; the testkit has not been run against a live OpenBao (no container daemon where it was written). The configuration (`secrets.store: openbao`) and its composition in the binary are built. Not yet built: the `VaultStore` port (named secrets) on OpenBao.
