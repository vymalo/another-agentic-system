# Built, proven, and what needs time

Part of the [roadmap](../ROADMAP.md), after [progress](progress.md).

*Read 2026-11-28 from `main`; checked 2026-12-19.* Every repository builds and passes its CI; **nothing has run against a live model, GitHub.com, a real identity provider or a real cluster.**

**Built and proven:** the log, dispatcher, A2A client, share, delete, usage ledger, secret and artifact stores, the chart and backups on kind. CI fails an incompatible change to the chat schema or the AG-UI goldens unless a `BREAKING CHANGE:` footer or a `!` says so (`cargo xtask check schema-compat`). Built on mocks and CI for R1: the chart's `edge.enabled: false` mode and the credential broker's first part (sys#334 B1). So are the injector templates, off by default, and the over-limit pause with its typed reason (`over_limit`). So were the 45 scenarios of `cargo xtask dev e2e-all`, green on `main` 2026-12-08. It lists 49 on 2026-12-18; its run on `main` is not re-read. See [features](../README.md#features). Since 2026-12-10 the application core is split into `orch-authz`, `orch-workers`, `orch-user-tools` and `orch-schedules` with no change in behaviour ([crates](../docs/architecture/05-orchestrator-crates.md)).

**Needs more time:** the first live run needs a real model, GitHub.com, an identity provider and the owner ([sys#202](https://github.com/vymalo/another-agentic-system/issues/202), [#205](https://github.com/vymalo/another-agentic-system/issues/205)). The load test needs a real cluster and a named first bottleneck.
