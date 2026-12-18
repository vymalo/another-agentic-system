# Thread as Markdown: forks, branches and errors

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

| Part | Rule |
|---|---|
| A fork | A fork's log holds its parent's events up to the fork, a `thread_forked` event, then its own. The marker is one italic line: `*The conversation above was copied from the chat "<title>"; what follows was said here.*` (`kind: fork`) or `*From here this is a new version: a message of the chat "<title>" was edited.*` (`kind: edit`). With no title (absent, empty or blank): `*The conversation above was copied from another chat; what follows was said here.*` and `*From here this is a new version: a message of an earlier chat was edited.*` The parent's id is not written. |
| Branches | Only the branch the exported thread is. An edit or a regenerated answer is a thread of its own and its log lacks the replaced version, so other versions (`‹ 2/3 ›`) are not in the file and nothing marks them. |
| Errors | `*Error: <message>*` for an `error` event. `*The agent failed: <detail>*` for a `failed` status (`*The agent failed.*` with no detail). `*The turn was stopped.*` for `canceled`. Message and detail are short strings. |
| A cut log | When `eventsTruncated` is true, the last line is `*The chat is longer than this file: it holds the first <N> events.*`, N being the number of events of the document, not a sequence number. |
