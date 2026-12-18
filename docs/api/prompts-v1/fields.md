# Prompts: the fields

Part of [prompts (v1)](../prompts-v1.md). Vectors: [`prompts.json`](../examples/prompts/prompts.json).

| Member | Rule | Error |
|---|---|---|
| `id` | Server-made: `p-` and 12 of `[a-z0-9]`; global, so a person in the audience fetches by id alone. A path id of another form is 400 `bad_request` | |
| `name` | `^[a-z0-9][a-z0-9-]{0,31}$`; unique per person (the `/name` of the `/` menu) | 400 `bad_name`; 409 `name_taken` |
| `title` | 1 to `MAX_TITLE` scalar values; no control character (U+0000-U+001F, U+007F-U+009F), no [bidirectional control or separator](text-rules.md#text-a-person-reads); no U+0020, U+0009, U+000A or U+000D at either end | 400 `bad_title` |
| `description` | 0 to `MAX_DESCRIPTION` (absent is empty); no control character but U+0009 and U+000A; no bidirectional control or separator | 400 `bad_description` |
| `body` | 1 to `MAX_BODY_BYTES` UTF-8 bytes; no control character but U+0009, U+000A, U+000D (so no U+0000: a database cannot store it); not only white space | 400 `bad_body` |
| `variables` | 0 to `MAX_VARIABLES` questions ([variables](variables.md)); absent is `[]` | 400 `bad_variable` (a count above 8: `at: "variables"`) |
| `audience` | 0 to `MAX_AUDIENCE` distinct role values; absent is `[]` (private) | 400 `bad_audience` |

Text and units: [text rules](text-rules.md).
