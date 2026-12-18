# Sharing

[Index](../reference.md).

Sharing a thread by a link that can be revoked, and reading a thread shared with you.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `shareThread` | mutation | Sets who may read a thread through its link. | `threadId`: `String`, `body`: `ThreadShareRequest` | `ThreadShareLink` |
| `unshareThread` | mutation | Stops sharing a thread. | `threadId`: `String` | `NoContent` (`{}`) |
| `rotateThreadShare` | mutation | Gives a shared thread a new link, which ends the old one. | `threadId`: `String` | `ThreadShareLink` |
| `getSharedThread` | query | Reads a thread that was shared with the signed-in person. | `token`: `String` | `SharedThread` |
