# Listing and deleting cloud agents (ADR 0131)

**List** is `GET /v1/owners/{owner}/agents`, kept to this owner's cloud agent ids (the `coder-<owner>` is not one):

| Platform state | Reported |
|---|---|
| `saving`, a `blocked` that may pass | `Starting` |
| `ready`, `degraded` | `Ready` |
| `suspended` | `Sleeping` |
| `deleting` | `Deleting` |
| a `blocked` that cannot pass | `Failed` |

**Delete** reads the `ETag`, then `DELETE` with `If-Match`. Another owner's id is `NotFound` without a request. No text of the person is in an error or `Debug`.
