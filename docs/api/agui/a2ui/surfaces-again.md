# A surface sent again

The same `surfaceId` is the same surface, under the `messageId` of the event that created it in every run ([the rule](../../ui-catalog-v1/version-8/surface-again.md)). Each snapshot is the whole surface that is alive, never the dead copies. A plan sent 200 times is one copy in the buffer and in every replay. Frame kinds, order and ids are unchanged; what changed is the **content of a snapshot after a re-create**, live and in replay alike.

So `PROJECTION_VERSION` rose to 2 (a client discards what it stored under another version, [`history.md`](../../history.md) rule 7), then to **3** at the v1.0 cutover, when surfaces not `"1.0"` began to be relayed (version 2 skipped them).

A copy in a later run is the live one and the earlier says it was updated, except for a **plan** (`surfaceId` starting `plan-`): its copies are matched by `surfaceId` and drawn once per stretch of the thread between two messages of a person, so a plan the person answered is never rewritten on the page (rule 4 of the catalog's rule).
