# Message parts: the members

Part of [Message parts (v1)](../message-parts-v1.md).

A run names its parts in `forwardedProps["vymalo.parts"]` ([`agui.md`](../agui.md)): an array of at most 16 parts, in order. `null`, empty and absent all mean none.

```json
"vymalo.parts": [
  { "kind": "data", "mediaType": "application/vnd.pages+json", "data": { "pages": [1, 2] } },
  { "kind": "file", "fileId": "file-0190c0de-0000-7000-8000-000000000001-1f0f…64 hex digits…" }
]
```

| Part | Members | Rule |
|---|---|---|
| data | `kind`, `mediaType`, `data` | `mediaType` is `application/json` or `application/<x>+json`. `data` is an object of at most 8 KiB; a message's data parts hold at most 32 KiB together. |
| file | `kind`, `fileId` | The id `uploadFile` answered. It names the thread, so the file MUST have been uploaded for this run's thread. |

No other member is taken: a file part with a size, type, name or link is refused, because the server reads what a file is from the person's own files. A message holds at most 10 files of at most 10 MiB each, 100 MiB together. The text stays in `messages`; a part never changes it. The prompt signature covers `forwardedProps`, so it covers the ids and data.

