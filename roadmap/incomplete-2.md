# Incomplete, continued

Part of the [roadmap](../ROADMAP.md), after [incomplete](incomplete.md).

Next: [three](incomplete-3.md).

| What | What proves it, or has never run | Card |
|---|---|---|
| Retention | R1 to R8 merged 2026-12-12 (#1006 to #1014; `retention_removed_total{class}`, ADR 0094); no run past 90 days | [sys#157](https://github.com/vymalo/another-agentic-system/issues/157) |
| Releases | `release.yml` green on `v0.33.0` to `v0.45.0` and on `v0.50.0` to `v0.55.1`; failed on `v0.32.0` and on `v0.46.0` to `v0.49.0` (read 2026-12-24; earlier failures in ADR 0106) | none |
| Desktop and mobile apps | desktop files published for `v0.50.0` to `v0.55.0`; the desktop run of `v0.55.1` failed, so that release has none (read 2026-12-24); mobile release never succeeded | none |
| The admin area (ADR 0045) | built: agents, models, shared objects, access and deployment (#1244, #1269, #1281); off until `/config.json` names the Platform API ([how](../docs/guides/operate/admin-area.md)); `platform-e2e.yml` runs it against the real Platform API in kind (#1299); no real cluster | none |
| A person's own model keys (ADR 0137) | built: write-only keys, a daily cap, a model picked for a chat (#1201, #1235, #1294, #1300); off without the `ownKeys` section ([keys](../docs/api/config/platform/own-keys.md)); no call to a real provider | none |
| GitHub App webhooks for a person's agent (ADR 0136) | built: inbox, routing to the owner's agent, [hook threads](../docs/api/hook-threads-v1.md) (#1162, #1166, #1196, #1213); no event from GitHub.com | none |
| Procedures with no screen in this web app | [main thread](../docs/api/main-thread-v1.md) (#1164), [comments and pins](../docs/api/comments.md) (#1183), [thread changes](../docs/api/thread-changes-v1.md), skills catalogue (#1179), team members added and removed (#1180), [tool approvals](../docs/api/approvals-v1.md) (#1151 for the embedded engine; #1308 for a cloud agent, off until `approvals.enabled` is set) | none |
