# Thread search: limitations

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

- No stemming, synonyms, typo tolerance, phrase or boolean query. Whole words, by their start.
- No segmentation of Chinese, Japanese or Thai: a run of letters with no space is one word.
- Only the first `MAX_WORDS` words of a title, description or message are searched.
- The result is the person's own threads, not shared links ([ADR 0040](../../architecture/09-architecture-decisions.md)). There is no search under `/api/shared` or `/api/public`.
- File names, step input and output, and reasoning are not searched, on purpose.
- The vectors use only Unicode 13 and earlier. Not checked: whether another runtime's tables agree beyond that.
- A fraction is its digits: `½` is `12`, and `1/2` is two one-digit words and finds nothing.
