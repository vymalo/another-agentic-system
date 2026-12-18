# Prompts: text rules and units

Part of [the fields](fields.md).

<a id="text-a-person-reads"></a>**Text a person reads** (title, description, a variable's texts) also refuses the bidirectional embeddings, overrides and isolates (U+202A-U+202E, U+2066-U+2069) and the line and paragraph separators (U+2028, U+2029), with the control-character error: a shared title that reorders what follows can pass for another person's. Zero-width joiners, the left-to-right and right-to-left marks and the rest stay allowed. The body follows its own row.

<a id="units"></a>**Units.** A length counts Unicode scalar values (an emoji is one), except the body and rendered text (UTF-8 bytes). An error offset counts UTF-16 code units (an emoji is two), as in [`thread-search-v1.md`](../thread-search-v1.md). A JSON string with a lone surrogate is 400 `bad_request`. The server never trims: white space at either end of a title is an error, and a text answer is rendered as sent.
