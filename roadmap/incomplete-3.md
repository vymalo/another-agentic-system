# Incomplete, continued again

Part of the [roadmap](../ROADMAP.md), after [incomplete, continued](incomplete-2.md).

| What | What proves it, or has never run | Card |
|---|---|---|
| The agent knows who the person is; a linked GitHub account | ADR 0064 (`identity/v1`): signed identity and keys (sys#973), link stores (#1015), link procedures (#1018), token lease (#1062) and renewal (#1084), chart config of links and lease (#1139; `deploy.yml` lints and renders `links-github.values.yaml`). The web screen is `web/src/app/links/page.tsx` (sys#1152); both halves with the real coder run on mocks (`cargo xtask dev e2e person`); never run against GitHub.com | [sys#278](https://github.com/vymalo/another-agentic-system/issues/278), [#279](https://github.com/vymalo/another-agentic-system/issues/279), [#280](https://github.com/vymalo/another-agentic-system/issues/280) |
| API keys and schedules | S1 to S7 merged (#1086, #1088, #1090, #1095, #1096, #1098, #1097); keys page with revoke (#1113); counters (#1109); tests `app/tests/api_key_roles.rs`, `schedule_following.rs`, `schedule_stopping.rs`; no live run | [sys#430](https://github.com/vymalo/another-agentic-system/issues/430), [#414](https://github.com/vymalo/another-agentic-system/issues/414) |
| A network tier per message | ADR 0062 (`network-tier/v1`): the orchestrator, the roles' cap and the web are built and run on mocks ([as built](../docs/api/network-tier-v1/as-built.md)); no agent lists it, because Adam has not built its side | none |
