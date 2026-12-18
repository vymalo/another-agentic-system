# Uploads: `request_upload` errors

Part of [3. The tool `request_upload`](request-upload.md).

**Errors** are tool errors (`isError: true`) with a code in the text:

| Code | When |
|---|---|
| `not_activated` | No message of this task activated it, or the live card no longer lists both extensions |
| `too_large`, `over_limit` | `size` over `maxBytes`; the job's file count or bytes (uploaded files count) would pass its limits |
| `unsupported` | The store cannot presign |
| `bad_request`, `caller_not_allowed` | A member missing or malformed; the caller is an asked agent |
| `task_over` | The thread is finished, or the token belongs to an earlier job |
| `unavailable` | The thread, registry, store or card could not be read now; retry. An unreadable card is this, not `not_activated` |
