# AG-UI binding: Reading a shared thread (9 of 9)

[All parts](../reading-a-shared-thread.md)

The card is read on every request and never cached (ADR 0008). A card that cannot be read in time
(3 s) gives the smaller document (fail closed): identity with the name only, and no `custom`. The
document is [the golden](../../examples/pages/connect-streams.md#connect-streams) `capabilities-<agent>.json`.
