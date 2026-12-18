# Prompt library (v1): units

Part of [A person's prompt library (v1)](../prompts-v1.md).

- A **length** is in Unicode scalar values (an emoji is one), the unit of JSON Schema's `maxLength`. The body and the rendered text are in **UTF-8 bytes**.
- An **offset** in an error is in **UTF-16 code units** (an emoji is two), as in [`thread-search-v1.md`](../thread-search-v1.md) and `Mention`.
- A JSON string with a lone surrogate is not text: `400 bad_request`.
- The server **never trims**. White space at either end of a title is an error. A text answer is rendered as sent: the client trims what a person typed, as the catalog says.
