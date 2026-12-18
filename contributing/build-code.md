# Build and test the code

Part of [Contributing](../CONTRIBUTING.md), after [set up](build.md).

```sh
cd orchestrator
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                    # no database: Postgres variants skip
ORCH_TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/orch_test cargo test --workspace
```

```sh
cd web
pnpm install --frozen-lockfile
pnpm check && pnpm typecheck && pnpm test && pnpm build
pnpm exec playwright install --with-deps chromium    # once
pnpm test:e2e                             # on the web's own mock server
```

The whole system on mocks (no account, key or network after the build): `docker compose --profile app up --build`, see [Test it locally](../dev/README.md#test-it-locally). The `dev/*-e2e.sh` scripts are in [`dev/README.md`](../dev/README.md); CI ([`.github/workflows`](../.github/workflows)) is the reference for what must pass.
