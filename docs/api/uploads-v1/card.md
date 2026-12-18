# Uploads: the card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/uploads/v1",
 "description": "Uploads large files to the bucket by a presigned URL the thread tools give.",
 "required": false}
```

Listed exactly. No `params`. The card must also list [`thread-tools/v1`](../thread-tools-v1.md), where the tool lives: a card that lists `uploads/v1` alone is read as listing neither.
