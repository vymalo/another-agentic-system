# A2A extension: thread tools (v1): The tools, part 3

Part 3 of [A2A extension: thread tools (v1): The tools](the-tools.md).

| Slice | Tools | Provider | Contract |
|---|---|---|---|
| built (6a, 2026-10-14) | `request_upload`: a presigned `PUT` for one file too large for the message, for an agent whose message activated `uploads/v1`. `main` only; listed to the thread's addressed agent only while the deployment offers uploads and its live card lists `uploads/v1` and `thread-tools/v1`. A refusal is a tool error whose text starts with a code (`not_activated`, `too_large`, `over_limit`, `unsupported`, `bad_request`, `caller_not_allowed`, `task_over`, `unavailable`). | uploads (a provider, `UploadTools`, mounted when `artifacts.upload` is set) | [`uploads-v1.md`](../uploads-v1.md#3-the-tool-request_upload) |

Next: [part 4](the-tools-4.md).
