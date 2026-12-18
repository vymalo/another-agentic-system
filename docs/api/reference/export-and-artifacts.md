# Export and artifacts

[Index](../reference.md).

The export, the files an agent handed over, and a person's own files. A file leaves as `FileFrame` and comes in as `Bytes`.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `exportThread` | stream | Streams a thread as one JSON file: its job, binding and whole log. | `threadId`: `String`, `webRevision?`: `String` | stream of `FileFrame` |
| `listThreadArtifacts` | query | Lists the files a thread's log names, by name, each with its versions. It reads: nothing is written. | `threadId`: `String` | `ThreadArtifacts` |
| `readArtifact` | stream | Streams a file an agent handed over to a thread the person may read, or says `file_erased` when the age sweep removed it. | `threadId`: `String`, `sha256`: `String`, `download?`: `Boolean` | stream of `FileFrame` |
| `readSharedArtifact` | stream | Streams a file of a thread shared with the signed-in person, or says `file_erased` when the age sweep removed it. | `token`: `String`, `sha256`: `String`, `download?`: `Boolean` | stream of `FileFrame` |
