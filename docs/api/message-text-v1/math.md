# Message text (v1): math

Part of [Message text (v1)](../message-text-v1.md). Math is **display math only**, between `$$` lines. A client that draws math (TeX) MUST read it by these rules, so one answer is the same formula everywhere:

1. A line holding only `$$`, up to a later line holding only `$$`, is a display formula. The lines between are its TeX.
2. A paragraph that is `$$...$$` and nothing else is one too.
3. `$$` anywhere else is text: "In bash, `$$` is the pid" holds no formula.
4. A `$$` block never closed is text. A streaming answer has not reached its end.
5. `$$` inside inline code or a fenced block is code.

## A formula that fails

- One the client cannot draw MUST show as its source, marked as an error by a colour **and** something else. Never a thrown error, never nothing.
- A formula MUST NOT do more than draw. Refuse `\href`, `\url`, `\includegraphics`, `\htmlId`, `\htmlClass`, `\htmlStyle` and `\htmlData`.
- A formula whose macros expand without end MUST be cut and shown as an error.
- A client that cannot draw math shows the whole block as text, `$$` lines included.

For assistive technology, a client SHOULD expose the formula itself (MathML or the platform's equivalent). A wide formula SHOULD scroll sideways and be reachable by keyboard.
