---
sidebarTitle: "Hook threads (v1)"
---

# Hook threads (v1): the runs a GitHub App webhook started

- **Status:** built in the orchestrator, for the Kombis that answer GitHub events ([ADR 0136](../architecture/09-architecture-decisions.md)).
- **Covers:** the kind `hook` of a thread, the `hook` member of `Thread`, the procedure `listHookThreads`, and how a person reads one.

## The rule

A run that a GitHub App delivery starts (a mention, a label, a comment, a review) belongs to a thread of the kind **hook**. It is an ordinary thread of the person's orchestrator. Its read carries `hook`, which is fixed at creation. Nobody is in the app when it starts, so the person finds it in a list of its own.

| Question | Answer |
|---|---|
| Is it in `listThreads`? | No. A hook thread has no row in the person's list, in either order, and no hit in `searchThreads`. |
| How is it listed? | By `listHookThreads`, for its owner alone. |
| How is it read? | By `getThread`, the thread's events and the run's stream, as any thread. The owner may answer an approval on it as on any thread. |
| What is `hook`? | `repository` (`owner/name`), `number` (the issue or pull request, when the event has one) and `event`: `issue`, `pull_request` or `comment`. It never holds the App's id: that is part of a webhook address. |
| Which Kombi? | The thread's `target.agentId`, as for any thread. |
| What does a later delivery do? | The message goes to the same thread. One issue or pull request has one hook thread for each person and App. |
| Does every call start one? | Yes. Every GitHub trigger makes a GitHub run, whatever the Kombi is ([Kombi roles](kombi-kinds-v1.md)). |
| What kind is the thread? | `github-run` when `hook` is set, `direct` otherwise. `hook` is the marker: a client reads `hook != null` as a GitHub run. |
| What are its messages? | Each delivery is a background message of the source `notification` ([message kinds](message-kinds-v1.md)). |
| What about threads made before this? | They stay as they were, in the person's list: no row is rewritten. |

## `listHookThreads`

`GET /api/hook-threads?limit=&before=`, procedure `listHookThreads(limit: Int?, before: String?): Thread[]`.

- The person's own hook threads, newest first by creation time. `limit` is 1 to 100 (default 50).
- `before` is the id of the last thread of the page before. An unknown or foreign id is an empty page. A page shorter than `limit` is the last.
- Each thread has a `state` and an `updatedAt`. They are the run's status and the time of its last change. `state` is one of `ThreadState`: `queued`, `working`, `blocked`, `done` and the rest.
- The caller needs `thread.read`, as for `listThreads`.

The id of a hook thread comes from the person, the App and the issue or pull request. It does not come from the clock. Only `createdAt` orders the list.
