---
sidebarTitle: "Artifact versions (v1)"
---

# Artifact versions (v1): the files a thread holds, by name

- **Status:** ⚠️ partial · `listThreadArtifacts` is built and tested on mocks. No web screen uses it yet.
- **Decided in:** a draft amendment to ADR 0067 and ADR 0133.

The log holds each hand-over of a file as an `artifact` event; the procedure groups them by name.

## The call

`POST /rpc/procedure.listThreadArtifacts { threadId }`. The thread must be the caller's (any other, or a missing one, is `404`). It needs `artifact.read` (else `403`) and an identity.

## The answer

```json
{"artifacts": [{"name": "plan.md", "versions": [
   {"version": 1, "seq": 4, "at": "…", "sha256": "…", "size": 120,
    "mediaType": "text/markdown"}]}],
 "truncated": false, "filesErased": false}
```

| Member | Meaning |
|---|---|
| `artifacts` | One entry per name, the last revised first. |
| `versions` | Oldest first; `version` counts from 1; `seq` is the log event. |
| `truncated` | The log holds older events than were read. |
| `filesErased` | The retention sweep erased the files. `readArtifact` answers `file_erased`. |

The fold: only an artifact with a file is listed. The same content handed over again right after itself is one version. A return to older content is a new version. At most the newest 1000 events are read (`ARTIFACT_LIST_WINDOW`).

## Client recipe

Call it on opening the artifacts and on each new `artifact` event. Show `versions[-1]`. Read with `readArtifact({threadId, sha256})`; `download: true` saves it. If `filesErased`, say the files are gone.
