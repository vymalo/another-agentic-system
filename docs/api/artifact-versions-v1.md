---
sidebarTitle: "Artifact versions (v1)"
---

# Artifact versions (v1): the files a thread holds, by name

- **Status:** ⚠️ partial · The procedure `listThreadArtifacts` is built and proved on the orchestrator's tests and the web's mock server. No web screen uses it yet: the artifacts panel is the next slice (A2 of the [epic](https://github.com/vymalo/another-agentic-system/issues/335)).
- **Decided in:** a draft amendment to ADR 0067 (slice A1) and ADR 0133 (one procedure per route), in the pull request that built it. The owner reconciles it.
- **Used by:** a chat client that shows the files an agent made, and the versions of a file that the agent revised.

## What it is

An agent that revises a file hands it over again under the same name. The log already holds each hand-over as an `artifact` event. This procedure reads those events and groups them by name. The orchestrator stores nothing new.

A client that only wants the newest file of each name reads `versions[-1]`. A client that shows a history reads them all.

## The call

```
POST /rpc/procedure.listThreadArtifacts     { threadId }
```

| Part | Rule |
|---|---|
| `threadId` | A thread of the caller's. Any other thread, and a thread that does not exist, is `404`. |
| permission | `artifact.read`, the permission that `readArtifact` needs. A role without it is `403`. |
| authentication | The caller's identity, like every procedure. Without one: `unauthenticated`. |

The orchestrator enforces both rules. A client that hides the screen is offering, not enforcing.

## The answer

```json
{"artifacts": [
   {"name": "plan.md",
    "versions": [
      {"version": 1, "seq": 4, "at": "2026-12-14T10:00:04Z", "sha256": "…64 hex…", "size": 120,
       "mediaType": "text/markdown", "filename": "plan.md"},
      {"version": 2, "seq": 9, "at": "2026-12-14T10:03:00Z", "sha256": "…64 hex…", "size": 180,
       "mediaType": "text/markdown", "filename": "plan.md"}]}],
 "truncated": false,
 "filesErased": false}
```

| Member | Meaning |
|---|---|
| `artifacts` | One entry per name. The artifact that was revised last comes first. |
| `versions` | Oldest first. `version` counts from 1. `seq` is the event of the log that handed the content over. |
| `sha256`, `size`, `mediaType`, `filename` | The kept file. `mediaType` is the type the store read from the bytes. `filename` is absent when the agent gave none. |
| `truncated` | `true` when the log holds older `artifact` events than the orchestrator read. The oldest versions of an artifact may be missing, and `version` then counts from the oldest one read. |
| `filesErased` | `true` after the retention sweep erased the files of this thread for age. The log still names them, and `readArtifact` answers `file_erased`. |

The rules of the fold:

1. Only an artifact that carries a file is listed. A link or a text has no file to open.
2. The same content handed over again directly after itself, under the same name, is one version.
3. A return to older content is a new version.
4. The orchestrator reads at most the newest 1000 `artifact` events of the thread (`ARTIFACT_LIST_WINDOW`).

An answer holds no URL. A client reads a file with `readArtifact`, by the thread and the `sha256`.

## Client recipe

1. Call `listThreadArtifacts` when the person opens the artifacts of a thread, and again when the thread's stream shows a new `artifact` event.
2. Show `versions[-1]` by default, and the other versions in a list.
3. Read a version with `readArtifact({threadId, sha256})`. Add `download: true` to save it.
4. When `filesErased` is true, say that the files are gone and still show the names.

## Verification

- `orchestrator/crates/app/src/app/thread_artifacts.rs`: the fold, as unit tests.
- `orchestrator/crates/api/tests/thread_artifacts.rs`: the procedure through the real router: versions, order, `404`, `401` and `403`.
- `web/mock/artifacts.test.ts` and `web/mock/server.contract.test.ts`: the mock folds a log the same way and answers the schema.

Proofs are on mocks and in-memory ports. No real store, bucket or browser ran.
