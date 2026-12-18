# The API: CrateStack RPC

Part of [web — chat surface](../README.md).

The orchestrator serves the chat API only as CrateStack RPC ([ADR 0125](../../docs/architecture/09-architecture-decisions.md)). That is `POST /rpc/procedure.<name>` behind the identity layer and `POST /public/rpc/procedure.<name>` without it. `../orchestrator/schema/chat.cstack` and `public.cstack` describe them. Nothing of the clients is committed. `pnpm gen:api` runs
`cratestack generate-typescript` (`@cratestack/cli`, pinned in `package.json`) on each schema into `src/lib/api/generated/`, and
`dev`, `build`, `typecheck` and `test` run it first.

Continued: [the-api-cratestack-rpc-2](the-api-cratestack-rpc-2.md).
