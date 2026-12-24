# Incomplete: started, or built but unproven

Part of the [roadmap](../ROADMAP.md).

| What | What proves it, or has never run | Card |
|---|---|---|
| Sign-in and roles | `cargo xtask dev e2e rbac` through the real oauth2-proxy with a mock issuer; no real provider | [sys#294](https://github.com/vymalo/another-agentic-system/issues/294) |
| Limits per person | built, mocks and CI only: per-role limits, messages per minute, thread and file meters (sys#1072), defaults (#1030), pause and mid-run stop (#1094), kill switch for jobs, schedules and erasure (#1082, `tests/blocks.rs`), public sharing limiter on the `RateLimiter` port (#1144), sandbox size (#1264); no live run (ADR 0081); sys#282 closed | [sys#282](https://github.com/vymalo/another-agentic-system/issues/282) |
| Signed prompts | ports, a statement builder, a test signer; no signing app (ADR 0087) | sys#294 |
| Agent-team | built on mocks: log kinds and bindings (#994), owner gate (#1025), idle state (#1093), idle push and gate (#1101, #1142, `core/tests/gate.rs`), preset editor (#987), turn header names the member (#1110), replay fix (#1108); examples `cargo xtask dev e2e team`, `cargo xtask dev e2e team-lead` (#1091, #1112); no live hand-off | [sys#377](https://github.com/vymalo/another-agentic-system/issues/377) |
| Push notifications | N1 to N4, notifications from the log with the `idle` kind (#1063, #1142, `app/tests/notify_from_log.rs`), web client (#1065), `cargo xtask dev e2e notify` (#1092); no real device | [sys#384](https://github.com/vymalo/another-agentic-system/issues/384) |
| Attachments; memory | server half; the web uploads a file for a `file` question (answer ids only); no composer control, no message that names a file (needs an ADR); memory: the store and the person's own notes and settings (slice M1), off by default; no agent tools and no web page (M2) | sys#335 |
| Orchestrator embedded, on SQLite | store and a killed app resuming, in CI; local agents and targets unfinished (E5) | sys#382 (closed 2026-12-15) |
| SQL adapters keep rules in the database | P0, P1 merged 2026-11-27 (ADR 0107) | ANR-1149 |

Next: [more](incomplete-2.md).
