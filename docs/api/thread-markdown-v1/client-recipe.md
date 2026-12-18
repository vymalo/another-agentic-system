# Thread as Markdown: client recipe for Copy and Quote

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

Both work on the source text of a message, as [`message-text-v1.md`](../message-text-v1.md) defines it, never on the drawn page. A selection is the exception.

| Action | A client |
|---|---|
| Copy | Puts the message's source text on the clipboard as `text/plain` only, never HTML. For an agent turn that is its answer and, where a surface was, a line `[Interface: <types>]` in order. A code block's own Copy copies only its code. A clipboard that refuses (permission denied, insecure page, no API) is said in words, visibly and to a screen reader. |
| Quote | Puts a Markdown block quote into the composer at its caret (the end when none), as its own paragraph, without sending. Focus goes to the box after the quote. See [what Quote quotes](quote.md). |
| A bound | The composer has no limit, so Quote keeps its own: 20,000 characters (UTF-16 units). A longer text is cut at the last whole line that fits, and the note says "The quote was cut at 20,000 characters." |
| Read-only | Quote needs a composer, so it is not offered on a shared link or to a person who may only read. Copy is always offered. |

A quote is the person's words. The API has no reference from a message to the one it quotes, and the text is sent like any other.
