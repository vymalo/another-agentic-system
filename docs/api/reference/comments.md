# Comments

[Index](../reference.md).

Notes on a thread's messages, and the messages it keeps pinned.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `createComment` | mutation | Writes a comment, or a reply, on a message of a thread. | `threadId`: `String`, `body`: `CommentInput` | `Comment` |
| `listComments` | query | Lists the comments of a thread, oldest first, open or resolved. | `threadId`: `String`, `cursor?`: `String`, `state?`: `CommentState` | `CommentPage` |
| `resolveComment` | mutation | Closes or opens again a whole thread of comments. | `threadId`: `String`, `commentId`: `String`, `body`: `ResolveCommentRequest` | `Comment` |
| `deleteComment` | mutation | Deletes a comment for good, and with a root its replies. | `threadId`: `String`, `commentId`: `String` | `NoContent` (`{}`) |
| `pinMessage` | mutation | Pins or unpins a message of a thread, or a comment (at most 20). | `threadId`: `String`, `messageId`: `String`, `body`: `PinRequest` | `PinnedMessage` |
| `listPins` | query | Lists the pins of a thread, in the order they were made. | `threadId`: `String` | `Pin[]` |
