# AG-UI binding: Reasoning (9 of 10)

[All parts](../reasoning.md)

| `kind` | When | Fields added |
|---|---|---|
| `file` | Anything else, including a `branch` or `checks` artifact the gate cannot use, a pull request without a usable URL and a file that was **not** kept (no `href`: it is followed by an `error` that says why, [ADR 0032](../../../architecture/09-architecture-decisions.md)) | nothing |

A client tells a kept file from the other `file`s by `href`. It fetches the file only from `href` (never from `uri`), draws
a `preview: "image"` as an `<img src>` and a `preview: "text"` as text, and offers every file as a download
(`?download=1`); it draws nothing for `preview: null`. The golden is [`file.events.json`](../../examples/file.events.json)
(its frames: [`agui/file.agui.json`](../../examples/agui/file.agui.json)).

`name`, `mimeType`, `uri` and `text` are kept as sent. The fields are derived from agent output:
a client shows `url` as a link only because the projection already checked it (`https`, no user
information, no backslash), and a card that names the repository and number of a pull request
shows the ones its own `url` says, with the host when it is not a well-known one (the web: off
github.com and gitlab.com), or the bare host when the URL names neither.
