# Words and keys

Vectors: [`fold.json`](../examples/thread-search/fold.json).

A **word** is a maximal run of Unicode categories L, M and N: `[\p{L}\p{M}\p{N}]+`. Anything else (space, punctuation, symbols, emoji) separates words. At most `MAX_WORDS` words of a text count: the 3,001st and later are searched and marked by nobody. A word has a start and an end, **UTF-16 code unit offsets** (`end` is after its last unit), so an emoji counts two.

The **key** of a word is what it is searched by:

1. Normalise to **NFKD**.
2. Remove every code point of category M.
3. Lower-case it (`toLowerCase` in JavaScript, `to_lowercase` in Rust).
4. Replace `œ` by `oe`, `æ` by `ae`, `ß` by `ss`, and the final sigma `ς` by `σ`.
5. Remove every code point that is not L or N (NFKD can leave a symbol, such as the fraction slash of `½`).

A word with **no key** (nothing left, or longer than `MAX_KEY`) is never matched. The limit is on the key because NFKD can make one letter into many (`ﷺ` is eighteen).

There is **no stemming, no language and no word segmentation**. A run of Chinese or Japanese letters with no space is one word, so only its start can match. The term `walked` does not find `walk`. A term is a *prefix* of a key, which covers plurals and typing as you go.

A **document** is a thread's title, its description, or one message. Its keys are those of its words.
