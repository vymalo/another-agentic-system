# Thread as Markdown: files and artifacts

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

| Part | Rule |
|---|---|
| Files | An `artifact` with a `file`: `- File: ` + the file name as a code span (the `filename`, else the artifact's `name`) + ` (<mimeType>, <size> bytes)` with the parts that exist. No bytes and no link, even if the artifact has a `uri`: the file wins, and the route that serves a file needs the owner's sign-in. |
| Other artifacts | `- Artifact: <name>`, then ` — <text>` when the text is one line of at most 200 Unicode scalar values (code points: `🎉` is one), then ` — <https://…>` when the `uri` starts with `http://` or `https://` (any case) and has no character below U+0021, no U+007F and no `<` or `>`. Any other scheme is not written. Name and text are short strings. |
