# The orchestrator's configuration file: sharing (11 of 14)

[All parts](../sharing.md)

The file age sweep marks the files of a thread as erased before it removes them. The mark lives in a table of its own, because the log
is never rewritten. A file the store no longer holds, in a thread with the mark, gets `410` and `code: file_erased`. The legacy route
and the three file procedures (`readArtifact`, `readSharedArtifact` and `readPublicSharedArtifact`) say it. A file that
never was is still `404`. A procedure's client sees a not-found error whose message starts with `file_erased:`, because CrateStack has
no status for a gone resource. A thread that is used again keeps new files, and loses them again after the age. If a removal fails, the
mark stays and the next pass removes the files. The files of a child session go with its parent thread.
