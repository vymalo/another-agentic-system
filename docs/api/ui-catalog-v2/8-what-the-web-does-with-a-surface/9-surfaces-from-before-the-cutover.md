# A2A extension: UI catalog (v2): 8. What the web does with a surface (4 of 11)

[All parts](../8-what-the-web-does-with-a-surface.md)

## 9. Surfaces from before the cutover

The owner's decision (2026-11-19, ADR 0075 decisions 4 and 6). A thread from before the cutover keeps its v0.9.1
surfaces in the log, and nothing is migrated:

- **Not drawn.** A surface whose operations are not `"1.0"` is shown as a card that says it was made by an earlier version
  of the app, with its operations folded and no live control.
- **Its actions refused.** An action on such a surface is refused with **422**, before anything is written.
- The agents' words in the thread are untouched, and its v1 catalogs stay in its log ([section 4](../2-digest-version-and-the-lock/3-from-the-web-to-the-orchestrator-4.md#4-in-the-log)).

R1 is the first release, so no released thread is affected; a thread from a test deployment shows the card.
