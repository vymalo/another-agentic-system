# A person's prompt library (v1): The variables, part 5

Part 5 of [A person's prompt library (v1): The variables](the-variables.md).

`required` is **`true` when absent, for every kind** (the web reads it so; version 7 says it for the five newer kinds, this page for all). A
`default` is what a client's form starts with; **the server never substitutes it**. **An integer member** (`min`, `max`, `from`, `to`) is any JSON
number whose value is an integer in range: `5`, `5.0` and `5e0` are 5, and `5.5`, a string and a number out of range are refused (`bad_variable` at the
member). A client that writes a whole double as `5.0` (Dart and JavaScript number types do) is not refused for it.

## The audience

[Vectors: `prompts.json`](../examples/prompts/prompts.json)

`audience` is a list of role values, the values of the **roles claim** of a person's credential ([ADR 0045](../../architecture/09-architecture-decisions.md)'s
grammar): each is 1 to `MAX_AUDIENCE_VALUE` bytes, every byte in 0x21 to 0x7E (no space, no non-ASCII); **`"*"` means everybody and is only allowed alone**.
At most `MAX_AUDIENCE` values, **counted once each**: `["a", "a"]` is `["a"]`. The server stores and returns the set sorted by bytes. Empty is private.
A violation is `bad_audience`.

Next: [part 6](the-variables-6.md).
