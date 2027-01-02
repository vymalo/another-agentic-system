# Person files: all files of a person

Part of [Person files (v1)](../files.md).

```
POST /rpc/procedure.listMyFiles      { query?, cursor?, limit? }          MyFiles; thread.read
POST /rpc/procedure.deleteMyFile     { sha256 }                           {}; thread.write
POST /rpc/procedure.replaceMyFile    { sha256, body: { threadId, sha256 } }   MyFile; thread.write
```

A file here is one **content**: the same bytes in three chats are one file with three `chats`. An API key gets `403`. The files of a project's chats belong to the project and are not listed.

## List

Newest first, 30 a page, at most 100 (`limit`). Ask the next page with `nextCursor` and the same `query`. A `query` is part of a name, in any case, and looks at the 1,000 newest files; `truncated` says that older ones were left out. A chat with no `title` is one the orchestrator does not hold: a device's own.

## Remove

The file goes out of every chat of the person, and so does the text that was read from it. The messages still name it, and an agent is told that it is not available any more. `503` means that a part of it is left: ask again.

## Replace

Upload the newer version with `uploadFile` or `joinFile` to one of the file's chats, then name both. It takes the place of the older one in every chat, and the older one is removed. The agents of those chats read the newer version from then on; the next message of each chat tells its agent, and brings the file.

A file is replaced by one of its sort: a picture by a picture, a document by a document, else `422`. `404` is a file that is not the person's, `400` the same file twice. After a failure, ask again: it goes on where it stopped.
