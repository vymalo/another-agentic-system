# Built, proven, and what needs time

Part of the [roadmap](../ROADMAP.md), after [progress](progress.md).

*Read 2026-11-28 from `main`; checked 2026-12-24.* Every repository builds and passes its CI; **nothing has run against a live model, GitHub.com, a real identity provider or a real cluster.**

**Built and proven:** the log, dispatcher, A2A client, share, delete, usage ledger, secret and artifact stores, the chart and backups on kind. CI fails an incompatible change to the chat schema or the AG-UI goldens unless a `BREAKING CHANGE:` footer or a `!` says so (`cargo xtask check schema-compat`). Built on mocks and CI for R1: the chart's `edge.enabled: false` mode and the credential broker's first part (sys#334 B1). So are the injector templates, off by default, and the over-limit pause with its typed reason (`over_limit`). So are the 49 scenarios of `cargo xtask dev e2e-all`, green on `main` at `3c859bc` on 2026-12-24 (job `coder-e2e`). See [features](../README.md#features). Since 2026-12-10 the application core is split into `orch-authz`, `orch-workers`, `orch-user-tools` and `orch-schedules` with no change in behaviour ([crates](../docs/architecture/05-orchestrator-crates.md)).

**Added 2026-12-18 to 2026-12-24, off by default or with no live run:**

- The admin area at `/admin`, and a person's own model keys ([rows](incomplete-2.md)).
- Sandbox limits: a rule refuses a run whose agent declares a sandbox over the limit (`sandboxCpu`, `sandboxMemory`, #1264).
- A shared Redis limiter for public links (#1155).
- A preview of the first 3 pages of a PDF of at most 10 MiB (#1187).
- A large file by upload slot, from the real coder to an S3 server (`cargo xtask ci upload-e2e`, #1207).

**Needs more time:** the first live run needs a real model, GitHub.com, an identity provider and the owner ([sys#202](https://github.com/vymalo/another-agentic-system/issues/202), [#205](https://github.com/vymalo/another-agentic-system/issues/205)). The load test needs a real cluster and a named first bottleneck.
