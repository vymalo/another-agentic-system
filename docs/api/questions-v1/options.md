# Questions (v1): an option

Part of [A2A extension: questions (v1)](../questions-v1.md); the kinds are on [their page](kinds.md).

| Member | Rule |
|---|---|
| `id` | As a question's, unique in it |
| `label` | Plain one-line text, 1 to 120 characters |
| `description` | Optional, plain, at most 300 characters |
| `recommended` | Optional, default `false`; at most one per `single` question. A client SHOULD preselect and mark it |
| `attachments` | Optional, 1 to 4 file references; 16 a set |
| `explore` | Optional helper ([part 2](2-answers-and-helpers.md#9-explore-a-helper-on-an-option)) |

An **attachment** is a [`file-refs/v1`](../file-refs-v1.md) reference `{fileId, mediaType, size, filename?}`, where `fileId` is `file-<thread>-<sha256>` and MUST name a file of the same thread. A client draws PNG, JPEG, GIF or WebP as a thumbnail and anything else as a chip. It fetches bytes like any thread file ([`files.md`](../files.md)), never from a link in the set.
