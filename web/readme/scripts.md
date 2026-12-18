# Scripts

Part of [web — chat surface](../README.md).

```sh
pnpm install
pnpm dev:mock      # mock contract server on :4010 + the app on :3000
pnpm dev           # the app only; put something that serves /rpc/*, /public/rpc/* and /api/* in front of it (the API is CrateStack RPC, below)
pnpm check         # Biome (lint + format), CI mode
pnpm gen:api       # the API clients, generated from ../orchestrator/schema/*.cstack into src/lib/api/generated (gitignored; dev, build, typecheck and test run it first)
pnpm typecheck     # the generated clients + tsc
pnpm test          # vitest: the RPC client and its streams, ThreadAgent, the goldens through the runtime, the app in jsdom, the mock
pnpm build         # the static export to out/, then each page's script hashes (Static export)
```

More: [scripts, continued](scripts-2.md).
