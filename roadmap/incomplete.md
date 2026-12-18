# Incomplete: started, or built but unproven

Part of the [roadmap](../ROADMAP.md).

| What | What proves it, or has never run | Card |
|---|---|---|
| Sign-in and roles | `dev/rbac-e2e.sh` through the real oauth2-proxy with a mock issuer; no real provider | [sys#294](https://github.com/vymalo/another-agentic-system/issues/294) |
| Limits per person | per-role limits and a messages-per-minute refusal only (ADR 0081) | [sys#282](https://github.com/vymalo/another-agentic-system/issues/282) |
| Signed prompts | ports, a statement builder, a test signer; no signing app (ADR 0087) | sys#294 |
| Agent-team | ledger, log kinds, push, bindings, hand-off gate, presets API; web edits presets | [sys#377](https://github.com/vymalo/another-agentic-system/issues/377) |
| Push notifications | N1 to N4 built; nothing yet makes a notification from the log | [sys#384](https://github.com/vymalo/another-agentic-system/issues/384) |
| Attachments; memory | server half, no web control; core types and rules only | sys#335 |
| Orchestrator embedded, on SQLite | store and a killed app resuming, in CI; local agents and targets unfinished (E5) | [sys#382](https://github.com/vymalo/another-agentic-system/issues/382) |
| SQL adapters keep rules in the database | P0, P1 merged 2026-11-27 (ADR 0107) | ANR-1149 |

Next: [more](incomplete-2.md).
