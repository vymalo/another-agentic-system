# Message text (v1)

How a client draws the text of an agent's answer (the `text` of an `agent_message`, and the live text of [`text-stream-v1.md`](text-stream-v1.md)). Only the web follows it so far. UI surfaces are in [`ui-catalog-v1.md`](ui-catalog-v1.md).

MUST, SHOULD and MAY are as in RFC 2119. The text is **untrusted**: an agent wrote it from pages and files it read. A client that follows the MUSTs draws it without running or fetching anything the agent did not mean to.

The dialect is CommonMark with the GitHub Flavored Markdown extensions (tables, strikethrough, task lists, autolinks), and nothing else.

| Part of the text | A client |
|---|---|
| Raw HTML (`<script>`, `<img onerror=...>`) | MUST NOT render it. Show the text as written |
| Links | MUST open only `http` and `https` URLs, outside the app, with no credentials, cookies or referrer. Any other scheme (`javascript:`, `data:`, `file:`) is shown as text |
| Images `![alt](url)` | MUST NOT fetch the URL: it can carry what the agent read. Show the alt text and, for `http(s)`, a link. Agent files are artifacts and `Image` components, fetched by reference |
| Fenced code | MUST show it as written in a monospace block that scrolls sideways, labelled with its language. An unknown or missing tag is plain text, never an error. Inline code is never coloured |
| `$5 or $10`, `\(...\)`, `\[...\]` | Not math: text, as written |
| `$$` blocks | [Math](message-text-v1/math.md) |

Also: [size limits, streaming, copy and quote](message-text-v1/limits.md).
