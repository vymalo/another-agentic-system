# Files and imports

[Index](../reference.md). More: [all files of a person](files-all.md).

The export, the files an agent handed over, and a person's own files. A file leaves as `FileFrame` and comes in as `Bytes`.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `uploadAttachment` | mutation | Keeps a file the person sends to one of their threads, and returns its reference. | `threadId`: `Uuid`, `data`: `Bytes`, `mediaType?`: `String`, `filename?`: `String` | `Attachment` |
| `importThread` | mutation | Makes a new thread of an export file the person brings, addressed to an agent. The file is the body, at most 4 MiB. | `agentId`: `String`, `title?`: `String`, `data`: `Bytes`, `mediaType?`: `String`, `filename?`: `String` | `ImportedThread` |
| `uploadFile` | mutation | Keeps a file the person attaches to a message, and returns its id. | `threadId`: `Uuid`, `data`: `Bytes`, `mediaType?`: `String`, `filename?`: `String` | `PersonFile` |
| `joinFile` | mutation | Makes one file of parts the person uploaded before, or names the parts that are missing. | `threadId`: `Uuid`, `body`: `FileJoin` | `FileJoined` |
| `readFile` | stream | Streams one of the person's own files. | `threadId`: `Uuid`, `sha256`: `String` | stream of `FileFrame` |
| `deleteFile` | mutation | Deletes one of the person's own files. | `threadId`: `Uuid`, `sha256`: `String` | `NoContent` (`{}`) |
| `deleteThreadFiles` | mutation | Deletes every file the person put in a thread. | `threadId`: `Uuid` | `NoContent` (`{}`) |
