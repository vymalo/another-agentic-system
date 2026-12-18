# History: routes

Part of [Thread history pages](../history.md).

| Operation | Route | Who | Projection |
|---|---|---|---|
| `getThreadHistory` | `GET /agui/threads/{threadId}/history` | the owner (`thread.read`) | the viewer's, as `connectThread` |
| `getSharedThreadHistory` | `GET /agui/shared/{token}/history` | a signed-in reader of an `internal` or `public` link | the reader's |
| `getPublicSharedThreadHistory` | `GET /agui/public/shared/{token}/history` | anybody, outside identity, for a `public` link | the public one |

Authorisation, and the one 404 for every way a thread or link does not work, are the connect routes' ([connect](../agui/connect-binding/connect-binding.md#connect-binding), [shared threads](../agui/reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)).

The `href` of a kept file in a page and in `carry.files` is the reference its reader reads it by; the path is not served. Read a file with `readArtifact` or a sibling ([ADR 0133](../../architecture/09-architecture-decisions.md)). On `getThreadHistory` it is `/api/threads/{id}/artifacts/{sha256}`; on the shared routes the link's own (`/api/shared/{token}/artifacts/{sha256}`, `/api/public/shared/{token}/artifacts/{sha256}`), as on the connect streams.
