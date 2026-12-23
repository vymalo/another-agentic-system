# Thread as Markdown: escaping

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

A **short string** is anything a participant wrote that the exporter writes in its own text. That covers the title, an agent's name, an artifact's name and text, a question, an error and a team member's failure reason.

1. Write it on one line. Runs of space, tab, CR and LF become one space, and the ends are trimmed.
2. Write each of `\` `` ` `` `*` `_` `~` `[` `]` `<` `>` `&` behind a backslash.
3. Write a word as a code span, with no escapes inside, if a reader would turn it into a link on its own. That is a word (between spaces) with `@`, with `www.` after a non-letter and non-digit, or starting `http:`, `https:`, `ftp:`, `mailto:` or `xmpp:` (any case). GFM reads those links after escapes, so an escape does not stop them.
4. A code span uses a backtick delimiter longer than any run inside, with a space inside when the text starts or ends with a backtick.

5. A member's reason starts a line. So a backslash also goes before a first `#`, `+`, `-` or `=`, and before the `.` or `)` after first digits.

Nothing else is escaped, so `Fix the bug.` stays. A message is never escaped: it is quoted.

## What is not escaped, and why

A message is written verbatim inside its quote: headings, links and raw HTML included. The quote makes it harmless to the file. It cannot end a turn, forge one or swallow the rest. It does not make raw HTML inert in a program that renders it, so that program will render a message's `<b>`.

The web shows raw HTML as text ([`message-text-v1.md`](../message-text-v1.md)), and the file cannot enforce that elsewhere. Read the file as text, or in a viewer that does not render raw HTML. Not checked: whether common Markdown viewers do.
