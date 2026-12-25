# Questions (v1): an option

Part of [A2A extension: questions (v1)](../questions-v1.md); the kinds are on [their page](kinds.md).

| Member | Rule |
|---|---|
| `id` | As a question's, unique in it |
| `label` | Plain one-line text, 1 to 120 characters |
| `description` | Optional, plain, at most 300 characters |
| `recommended` | Optional, default `false`; at most one per `single` question. A client SHOULD preselect and mark it |
| `code` | Optional, plain text of 1 byte to 2 KiB: the lines the option stands for. Only for a client that says it reads it (below) |
| `attachments` | Optional, 1 to 4 file references; 16 a set |
| `explore` | Optional helper ([part 2](9-explore.md)) |

**`code` needs a word from the client.** Older readers refuse a set with a member they do not know. So an agent sends `code` only when the person's latest message carries, in its `metadata`, `"https://agents.vymalo.com/a2a/extensions/questions/v1": {"optionCode": true}`. Without it, the agent puts the code in the question's `description`. Adam does this since [adam#1095](https://github.com/vymalo/another-adam-rs/pull/1095). The orchestrator sends the word with every message to an agent whose live card lists the extension, and gives each client the form it reads ([the orchestrator](8-the-orchestrator.md)).

An **attachment** is a [`file-refs/v1`](../file-refs-v1.md) reference `{fileId, mediaType, size, filename?}`, where `fileId` is `file-<thread>-<sha256>` and MUST name a file of the same thread. A client draws PNG, JPEG, GIF or WebP as a thumbnail and anything else as a chip. It fetches bytes like any thread file ([`files.md`](../files.md)), never from a link in the set.
