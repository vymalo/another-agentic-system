# All files of a person

[Index](../reference.md). Every file a person uploaded, whatever the chat: [the contract](../files/all-files.md).

Every file a person uploaded, whatever the chat.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyFiles` | query | Lists the files the person uploaded in all their chats, newest first, by page. | `query?`: `String`, `cursor?`: `String`, `limit?`: `Int` | `MyFiles` |
| `deleteMyFile` | mutation | Deletes a file in every chat that holds it. | `sha256`: `String` | `NoContent` (`{}`) |
| `replaceMyFile` | mutation | Puts a newer version in the place of a file, in every chat that holds it. | `sha256`: `String`, `body`: `MyFileReplacement` | `MyFile` |
