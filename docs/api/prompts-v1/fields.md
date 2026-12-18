# Prompt library (v1): the fields

Part of [A person's prompt library (v1)](../prompts-v1.md). Vectors: [`prompts.json`](../examples/prompts/prompts.json).

| Member | Rule | Error |
|---|---|---|
| `name` | `^[a-z0-9][a-z0-9-]{0,31}$`; **unique per person** (the `/name` of the `/` menu) | 400 `bad_name`; 409 `name_taken` |
| `title` | 1 to `MAX_TITLE` scalar values; no control character (U+0000 to U+001F, U+007F to U+009F), no [bidirectional control or separator](text.md); not starting or ending with U+0020, U+0009, U+000A or U+000D | 400 `bad_title` |
| `description` | 0 to `MAX_DESCRIPTION` (absent is empty); no control character except U+0009 and U+000A, no bidirectional control or separator | 400 `bad_description` |
| `body` | 1 to `MAX_BODY_BYTES` UTF-8 bytes; no control character except U+0009, U+000A, U+000D (so **no U+0000**: a database cannot store it); not only white space | 400 `bad_body` |
| `variables` | 0 to `MAX_VARIABLES` questions ([variables](the-variables.md#the-variables)); absent is `[]` | 400 `bad_variable` (a count above 8 is `at: "variables"`) |
| `audience` | 0 to `MAX_AUDIENCE` distinct role values; absent is `[]` (private) | 400 `bad_audience` |

Titles and descriptions are [text a person reads](text.md); the server makes the **id**: `p-` and 12 characters of `[a-z0-9]`. It is global, so a person in the audience fetches a shared prompt without knowing its author. A path id of another form is `400 bad_request`.
