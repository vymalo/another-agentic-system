# Person files: read and delete

Part of [Person files (v1)](../files.md).

## Read

```
POST /rpc/procedure.readFile     { threadId, sha256 }     a stream of FileFrame
```

It sends the caller's own file, so a bubble on another device can show it. It needs `thread.read`. A `head` item comes first (`mediaType`, `contentDisposition: attachment`, `cacheControl: private, no-store`, `size`), then `data` items of at most 256 KiB. A stream that ends with an error item is not the whole file. A bad hash (not 64 lower-case hex digits) is `400`; a file not the caller's or not there is `404`.

## Delete

```
POST /rpc/procedure.deleteFile            { threadId, sha256 }   one file; thread.write
POST /rpc/procedure.deleteThreadFiles     { threadId }           every file the caller put in the thread; thread.delete
```

Both answer `{}`, also for what is not there. A thread of another person is `404`. Use the first to take a file out of a draft, the second for a thread the orchestrator does not hold. A message that already names a deleted file then names nothing, and a later send of it fails.

## What else removes files

| Event | What happens |
|---|---|
| The caller, or the retention sweep, deletes a thread | Its files go, with those of its edits and child sessions. |
| A person's account is erased | `erase_person_files` removes every file of that account and no other. |
| A thread is forked | Each file the copied messages name is copied to the fork's thread, for the person who forks. |

A file is kept until its thread is deleted; one uploaded and never sent stays until then.
