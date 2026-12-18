# Thread as Markdown: what Quote quotes

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

- A caret inside a word puts the quote after that word, so a word is never split. A second quote goes after the first, which stays.
- Text selected inside one message: the selection as the page shows it, as text with no markup. Never the label or Copy button of a code block's header.
- A selection inside one code block: the code in a fenced block inside the quote. The fence is longer than any backtick run in the code, and the language is the label.
- A selection that touches rendered math: the drawn text holds the hidden MathML too, so it would appear twice. The source of the smallest run of whole top-level blocks that covers it is quoted, or the whole message when that cannot be told.
- No selection, or one that touches no message or only another one: the whole message's source text.
- A selection that touches two or more messages quotes nothing and says why. The note goes away at the next selection or action.
