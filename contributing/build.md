# Set up, build and test

Part of [Contributing](../CONTRIBUTING.md). You need Rust (the orchestrator pins its toolchain in `orchestrator/rust-toolchain.toml`). You need Node 26 with pnpm for the web. You need Docker with Compose v2 for the local stack. A Postgres 16 is optional: database tests skip without one.

```sh
git config core.hooksPath .githooks       # once per clone: Conventional Commits hook
npm --prefix tools/docs-check ci          # once per clone
node tools/docs-check/check-docs.mjs      # diagrams parse, relative links and images resolve
npm --prefix tools/agui-conformance ci    # once per clone, for the next line
node tools/agui-conformance/check.mjs     # AG-UI goldens read cleanly through the reference client
node tools/agents/sync.mjs --check        # after editing .agents/agents: run without --check to write the links
sh deploy/chart/tests/render-check.sh     # needs helm: the chart's render and refusals
```

Then [build and test the orchestrator and web](build-code.md).
