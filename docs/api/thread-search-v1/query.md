# The query and when a document matches

Vectors: [`query.json`](../examples/thread-search/query.json).

`q` is read in this order:

1. **Trim** U+0020, U+0009, U+000A and U+000D from both ends, and only those. Nothing left: **400 `query_empty`**.
2. More than `MAX_QUERY_LENGTH` code points: **400 `query_too_long`**.
3. Read the words of `q` and take each key.
4. Cut each key to `MAX_KEY` code points, drop keys under `MIN_TERM`, drop a key an earlier one equals, keep the first `MAX_TERMS`. These are the **terms**.

A **lone surrogate** (`"\ud800"`) is not text: the body is a 400 `bad_request`. A vulgar fraction folds like a letter: `½` is the term `12`, so `1/2` (two dropped one-digit words) does not find it.

A query with **no term** (`a`, `!!`) is not an error: **200 with `terms: []` and no result**.

There is **no query syntax**. Quotes, `OR`, `-`, `*`, `:`, `|`, `&`, `!`, parentheses and SQL are punctuation or words. A server MUST NOT put `q` or text from it into a SQL string, a database query language or a log line. Only the terms, which are letters and digits, may reach an index.

## When a document matches

A document **matches** when **every term is a prefix of the key of at least one of its words** (two terms may prefix the same word). Terms are never split between documents: `tomatoes basil` finds a message with both, not a thread whose one message has `tomatoes` and another `basil`.

A thread is a **hit** when its title, description or at least one message matches.
