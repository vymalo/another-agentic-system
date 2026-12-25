# Milestones

Part of the [roadmap](../ROADMAP.md). M1 comes before M2. M4 and M5 run alongside and can start now. Launch needs all four. Each has an epic holding its live ticket list. M6 to M11 are capability, not launch. The epics of M2 and M4 closed on 2026-12-24, with no live run yet. Epic counts verified on 2026-12-24. Sub-issues come from the epic's `sub_issues_summary` and `/sub_issues` list (`gh api`). Gaps are the ticked and unticked boxes in the epic body.

| Milestone | Goal | Epic |
|---|---|---|
| **M1** A coder safe for many people | one person's run cannot read, change or act on another's work, or reach the coder's secrets | [sys#273](https://github.com/vymalo/another-agentic-system/issues/273), 12 of 13 sub-issues closed; open: platform#54 |
| **M2** Usage and limits per person | know each person's tokens and sandbox time; refuse a run when over limit or too many runs | [sys#274](https://github.com/vymalo/another-agentic-system/issues/274), 5 of 5 sub-issues closed |
| **M4** Scale and operations | databases, dispatcher and run pods hold about 200 runs at peak, and someone is told before they run out | [sys#276](https://github.com/vymalo/another-agentic-system/issues/276), 4 of 4 sub-issues closed (sys#290 to #292, adam#127) |
| **M5** Data protection and trust | people delete their data; abuse controls | [sys#277](https://github.com/vymalo/another-agentic-system/issues/277); 3 of 4 sub-issues closed; "Delete my account" built; abuse controls (sys#295, open, no sub-issues): invite-only gate (#1032) and kill switch (#1082) merged; `person.block` and the open mode `verify` built |
| **M6 to M11** | durable work primitives, sleep and wake, inspector, agent conversations, sandboxed execution, operations | [sys#402](https://github.com/vymalo/another-agentic-system/issues/402) to [#407](https://github.com/vymalo/another-agentic-system/issues/407); M6 3 of 6 gaps ticked, 1 of 1 sub-issue closed; M7 to M11 have no sub-issues, 0 of 19 gaps ticked |
