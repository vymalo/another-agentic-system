# Attachments: the refusals

Part of [Attachments (v1)](../attachments.md). Each message leads with the `code`: `<code>: <detail>`. A client acts on the code.

| Status | `code` | When |
|---|---|---|
| 400 | `empty_body` | An empty file is not kept. |
| 400 | `bad_media_type` | `mediaType` is not one `type/subtype`. |
| 400 | `bad_filename` | The name cleans to nothing. |
| 400 | `bad_request` | An argument that is not one (a control character in `filename`). |
| 400 | `too_large` | Over 10 MiB or the lower `artifacts.maxFileBytes` (a procedure keeps no 413). **Nothing was stored.** |
| 403 | `forbidden` | The roles lack `thread.write` ([ADR 0033](../../architecture/09-architecture-decisions.md)). |
| 404 | none | No such thread, or not the caller's. |
| 503 | `attachments_unavailable` | No artifact store (`artifacts.store` unset). |
| 503 | none | The store failed, with `Retry-After`: send the bytes again. |

**Nothing is stored before every check passes.** The size is held in order: a `Content-Length` over the cap is refused before the body is read; a body without a length is read up to the cap, and the chunk that would pass it is refused (a body that lies is cut, never buffered whole); then the application checks the bytes again before calling the store.
