# A person's files and imports

[Index](../reference.md).

The export, the files an agent handed over, and a person's own files. A file leaves as `FileFrame` and comes in as `Bytes`.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `uploadAttachment` | mutation | Keeps a file the person sends to one of their threads, and returns its reference. | `threadId`: `String`, `data`: `Bytes`, `mediaType?`: `String`, `filename?`: `String` | `Attachment` |
| `importThread` | mutation | Makes a new thread of an export file the person brings, addressed to an agent. The file is the body, at most 4 MiB. | `agentId`: `String`, `title?`: `String`, `data`: `Bytes`, `mediaType?`: `String`, `filename?`: `String` | `ImportedThread` |
| `uploadFile` | mutation | Keeps a file the person attaches to a message, and returns its id. | `threadId`: `String`, `data`: `Bytes`, `mediaType?`: `String`, `filename?`: `String` | `PersonFile` |
| `readFile` | stream | Streams one of the person's own files. | `threadId`: `String`, `sha256`: `String` | stream of `FileFrame` |
| `deleteFile` | mutation | Deletes one of the person's own files. | `threadId`: `String`, `sha256`: `String` | `NoContent` (`{}`) |
| `deleteThreadFiles` | mutation | Deletes every file the person put in a thread. | `threadId`: `String` | `NoContent` (`{}`) |
