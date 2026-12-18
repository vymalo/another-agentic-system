# System tests

Part of [web — chat surface](../README.md).

`pnpm test:e2e:system` runs the UI in Chromium against the **real orchestrator**, with no mock of the API. It uses the `orchestrator` binary on Postgres, and two scripted A2A agents from `orch-fake-agent` (a test-only binary of the orchestrator workspace). It uses the production build of this app, with `/rpc/*`, `/public/rpc/*` and `/api/*` rewritten to the orchestrator. Identity plays oauth2-proxy: the browser
context sends `X-Auth-Request-Email` and the orchestrator runs without `AUTH_DEV_USER`.

```sh
(cd ../orchestrator && cargo build --locked -p orchestrator -p orch-testsupport \
  --bin orchestrator --bin orch-fake-agent)
createdb orch_system            # empty and dedicated: the tests TRUNCATE it
export ORCH_BIN=$PWD/../orchestrator/target/debug/orchestrator
export FAKE_AGENT_BIN=$PWD/../orchestrator/target/debug/orch-fake-agent
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/orch_system
pnpm test:e2e:system
```

Continued: [system-tests-2](system-tests-2.md).
