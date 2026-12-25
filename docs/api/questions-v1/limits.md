# Questions (v1): the limits

Part of [A2A extension: questions (v1)](../questions-v1.md).

| What | Limit |
|---|---|
| Questions a set | 1 to 8 |
| Options of a `single` or `multiple` question | 2 to 20 |
| `title`; `prompt` (plain text) | 80; 200 characters |
| `intro`, a question's `description` | 2 KiB each, Markdown |
| Option `label`; option `description` | 120; 300 characters |
| Option `code` | 2 KiB, plain text |
| Attachments | 4 an option, 16 a set |
| `explore` | 1 an option, 3 a set; `brief` 2 KiB |
| Other, a `text` answer, an answer entry's `description` (the person's note) | 2,000 characters |
| Files of a `file` answer | 1 to 4 (`maxFiles`) |
| A set; an answer, as JSON | 64 KiB; 16 KiB |

For an agent whose live card lists the extension, `getAgentCapabilities` lists these numbers under `custom["vymalo.questions"]`. A client can then check a draft before sending.
