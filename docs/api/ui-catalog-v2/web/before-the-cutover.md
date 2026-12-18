# 9. Surfaces from before the cutover

The owner decided on 2026-11-19 (ADR 0075, decisions 4 and 6). A thread from before the cutover keeps its v0.9.1 surfaces in the log. Nothing is migrated.

- **Not drawn.** A surface whose operations are not `"1.0"` is a card saying an earlier version of the app made it. Its operations are folded and it has no live control.
- **Its actions refused** with **422**, before anything is written.
- The agents' words in the thread are untouched, and its v1 catalogs stay in the log ([the log](../transport/orchestrator-log.md)).

No released thread is affected (R1 is the first release); a thread from a test deployment shows the card.
