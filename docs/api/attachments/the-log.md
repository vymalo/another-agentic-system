# Attachments: the log and what the agent gets

Part of [attachments (v1)](../attachments.md).

## The log

```json
{"text": "What is in this picture?",
 "parts": [{"kind": "file", "sha256": "<64 lower-case hex digits>", "size": 1234, "mediaType": "image/png",
            "filename": "dot.png"}]}
```

`user_message.parts` is a list of `data` and `file` parts. The server fills a file part from the store. It holds no URL and no bytes (ADR 0032, decision 1), and neither does the outbox.

## What the agent gets

One A2A URL part per file, with `mediaType` and `filename` (when it has one). The URL is the link of decision 1. An `image/*` media type marks an image, and there is no second field. What the pinned adam does with the part is open item 5.

## Two readers that must learn the new reference

`core::file_refs` reads the file parts of `user_message` events as well as `artifact` events, so a fork copies the files its messages name (ADR 0128). The share links' `log_names_file` still reads only `artifact` events. So a share link would miss a file a user message names. That is what decision 4 asks for now. Opening attachments to a link's reader is a later, deliberate choice.
