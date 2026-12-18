# Person files: refusals and limits

Part of [Person files (v1)](../files.md). Each refusal is an RFC 9457 problem; a client acts on `code`.

| Status | `code` | When |
|---|---|---|
| 400 | `empty_body` | The body is empty. |
| 400 | `bad_media_type` | Not one `type/subtype`. |
| 400 | `bad_filename` | The name is not usable. |
| 400 | none | The hash is not 64 lower-case hex digits. |
| 400 | `too_large` | Over 10 MiB or the deployment's lower cap (a procedure keeps no 413). Nothing was put. |
| 401 | none | No identity. |
| 403 | `forbidden` | The roles lack the permission the route names. |
| 404 | none | No such thread or file, or not the caller's. |
| 503 | `attachments_unavailable` | The deployment keeps no files. |
| 503 | none | The store failed; send it again. |

## Limits of a message

These belong to the message that names the files, not to these routes: at most 10 files, 10 MiB each, 100 MiB together.
