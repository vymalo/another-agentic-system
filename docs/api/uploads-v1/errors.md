# Uploads: `request_upload` errors

Tool errors (`isError: true`), never a protocol error, with the code in the text:

| Code | When |
|---|---|
| `not_activated` | No message of this task activated the extension: the deployment offers none, or the live card no longer lists `uploads/v1` and `thread-tools/v1` |
| `too_large` | `size` over `maxBytes` |
| `over_limit` | The job's file count or bytes (counting uploaded files) would be exceeded |
| `unsupported` | The store cannot presign |
| `bad_request` | A member is missing or malformed |
| `caller_not_allowed` | The caller is an asked agent |
| `task_over` | The thread is finished, or the token belongs to an earlier job |
| `unavailable` | The thread, registry, store or card could not be read now: try again. A card that cannot be read is this, not `not_activated` |
