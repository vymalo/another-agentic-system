# Thread search: the snippet

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

[Vectors: `snippet.json`](../examples/thread-search/snippet.json)

No markup is written. A client draws the plain and marked runs itself and MUST NOT read the text as markup.

1. **Flatten.** Replace every run of U+0020, U+0009, U+000A and U+000D by one space and trim the ends. Offsets below are UTF-16 code units of this text.
2. **First match.** The first word whose key starts with a term. None: no snippet.
3. **Start.** Look at up to `CONTEXT_WORDS` words before the first match. Of those that start no further than `CONTEXT_UNITS` before it, take the earliest. Its start is the window's start. With none, the match's own start.
4. **End.** The window ends at the end of the last word that ends no later than start plus `WINDOW_UNITS`, and never before the first match ends.
5. **Edges.** If the window's first word is the text's first word and starts within `EDGE_UNITS`, the start becomes 0. If its last word is the text's last word (none follows, even beyond `MAX_WORDS`) and the text ends within `EDGE_UNITS`, the end becomes the length. So `"login" is bad` keeps its quotes.
6. **Result.** `text` is the text between start and end. `cutStart` is `start > 0`. `cutEnd` is `end < length`. `matches` are the words inside the window whose key starts with a term, as `{start, end}` relative to `text`. Edges are word edges, so a window never splits a surrogate pair.

A client writes "…" before when `cutStart` and after when `cutEnd`. See [the boundaries](snippet-boundaries.md).
