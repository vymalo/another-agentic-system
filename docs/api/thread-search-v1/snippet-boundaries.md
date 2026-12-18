# Thread search: snippet boundaries and vectors

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

Every comparison in [the snippet](the-snippet.md) is inclusive:

- a context word that starts exactly `CONTEXT_UNITS` before the first match is in;
- a word that ends exactly `WINDOW_UNITS` after the start is in;
- leftover text exactly `EDGE_UNITS` long is kept.

The vectors have the boundary on both sides of each (100 and 101, 200 and 201, 20 and 21).

Only U+0020, U+0009, U+000A and U+000D are whitespace to the snippet. A no-break space (U+00A0) or a line separator (U+2028) is a character of the text.

The `MAX_WORDS`-th word can end a window. The text's end is kept after it only when no word follows, not even one beyond `MAX_WORDS`.

A client MAY use its own length for what it shows. The offsets always stay in UTF-16 units of `text`.

## The vectors of the corpus

`corpus.json` holds a person's threads. `queries/*.json` holds what each request answers. That is the `terms`, the ordered `results` (`id`, `rank`, `messageHits`, `hits`) and whether a next page exists, or the `code` of the 400. A request with `"cursor": "$previous"` sends the `next` of the answer before it.

Each file is one rule. They cover rank order, the three-hit limit, a replaced message, a fork, an archived thread and a branch. They also cover accents, Cyrillic, CJK, digits, hostile text, no terms, paging and the refusals.
