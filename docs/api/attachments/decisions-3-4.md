# Attachments: decisions 3 and 4

Part of [attachments (v1)](../attachments.md).

## 3. A new thread's first message

- **Question:** can the message that creates a thread carry attachments?
- **Decision:** no. This is a documented limit, to be handled before the web's upload control ships.
- **Reason:** an upload goes to a thread, and an upload to a thread that does not exist is `404`. No call creates a thread ahead of its first message: `/api/threads` is `GET` only, and the run that carries the first message creates the thread.
- **Rules out:** attachments on that run, and an upload that belongs to no thread. It does not say how the limit will be handled.

The same holds for a run that creates a fork with its first message (`forwardedProps["vymalo.fork"]`). The fork has no files of its own to name before that run.

[Decision 4](decision-4.md).
