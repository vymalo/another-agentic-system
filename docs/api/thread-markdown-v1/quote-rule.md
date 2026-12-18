# Thread Markdown: a message is a block quote

Part of [thread as Markdown](../thread-markdown-v1.md).

**What a participant wrote is only ever written as a block quote: every line of it behind `> `, an empty line behind a bare `>`, and the
text otherwise untouched.** The file's own lines (the front matter, the `#` title, the `## <who>` headings, the italic lines and the lists
below) are never inside a quote and never start with `>`. In CommonMark a block quote is a container: an open code fence, an open HTML
block or a heading written inside one cannot escape it, so **nothing a person or an agent wrote can become a heading, a turn or the end of
the file**. A client does not repair anything in a message (it closes no fence, escapes no heading): it quotes it.

**Round trip.** Remove the first two characters, `> `, of every line of the quote; a line that is exactly `>` is empty. A line of spaces keeps them (`>`, a space, the spaces). Trailing spaces **inside** a message are kept; only the end of the whole message is trimmed.

What counts as the message: CR and CRLF are read as LF; the lines at the start that hold only spaces (U+0020) and tabs (U+0009) are
dropped; the spaces, tabs and line feeds at the end are dropped. That is all: whitespace here is exactly U+0020, U+0009, U+000A and U+000D,
never a language's idea of it, so a no-break space is text. A message with nothing left is written as `*Empty message.*` for the person and
leaves out the agent's answer.
