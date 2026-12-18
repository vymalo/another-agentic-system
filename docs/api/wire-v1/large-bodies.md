# Wire: large bodies

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

The compact signed wire can carry up to 64 MiB. Each route keeps its own lower limit, and large files go through object storage.

| Rule | Value |
|---|---|
| Ceiling of the compact signed wire | 64 MiB, the edge's largest signed stream |
| A procedure of the resource API | 1 MiB, unchanged (ADR 0121) |
| `runAgent` | 8 MiB, unchanged (ADR 0121) |
| A person's file through the API | `artifacts.maxFileBytes`, 10 MiB by default |
| The agents' listener | 1 MiB |
| A chunk of a signed stream | at most 1 MiB. A verifier holds one chunk at a time. |
| A file over a route's limit | a presigned `PUT` to object storage, then its key |

How a server [handles a large body](large-body-handling.md).
