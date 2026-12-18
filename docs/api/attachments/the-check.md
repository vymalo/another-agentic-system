# Attachments: the check

Part of [attachments (v1)](../attachments.md).

## The check

After `writable_thread` (`thread.write`, and the thread is the caller's), each hash is looked up under that thread's prefix, `threads/<thread>/<sha256>`, before anything is committed. A hash that is not there refuses the whole message. The refusal does not reveal whether the file exists elsewhere, because the orchestrator does not look elsewhere. With decision 1, a store that cannot sign refuses the message `422`. The other refusals' statuses and codes are not decided here.

**What "the sender's file" means.** A file is stored only as `threads/<thread>/<sha256>`, and no upload is recorded against a person. The check can say only that the file is in this thread, which the sender can write to. It cannot say the sender uploaded it, and a file an agent handed over to the same thread passes too. Two uploads of the same bytes in a thread are one file.

[The log](the-log.md).
