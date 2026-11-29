---
sidebarTitle: "Status"
---

# Status

Where the build stands, moved from the opening of the agent guide (`CLAUDE.md`).

**Status (2026-10-03): the MVP is complete against its build order** (`docs/mvp.md`, ADR 0037,
proposed) — `orchestrator/` and `web/` carry every slice and every requirement of `docs/vision.md` that is not listed there
as post-MVP (the plan beyond it, "LibreChat-grade" with every API and the UI client-agnostic, is ADR 0067, proposed).
**Complete is not accepted:** everything is proven on mocks (`dev/` scenarios, Rust tests, the web's Playwright specs on its own
mock server); no live model, GitHub.com, platform or live web page was used (the browser agent, ADR 0057, reads a local page; the
browser in the football example is a mock), and the owner, who judged the first build not ready on 2026-10-01, has not tried this
state. What is built, how it is proven and what is not: `docs/vision.md`; the build order and the post-MVP list: `docs/mvp.md`.
