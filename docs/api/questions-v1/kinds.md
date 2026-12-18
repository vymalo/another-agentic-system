# Questions (v1): kinds and options

Part of [A2A extension: questions (v1)](../questions-v1.md); the set is on [its page](set.md).

| Kind | The person | Members | The answer holds |
|---|---|---|---|
| `single` | Picks one option or writes Other | `options` (2 to 20) | One option id, or `other` |
| `multiple` | Picks several, may write Other | `options`; `min`, `max` | Option ids, `other` if written; the count is `min` to `max` |
| `text` | Writes | `multiline` (default `false`), `maxLength` (1 to 2,000) | `value`, a string |
| `number` | Types a number | `min`, `max`, `step`, `unit` (1 to 16 characters), all optional | `value`, a decimal string |
| `date` | Picks a day | `min`, `max` optional | `value`, `YYYY-MM-DD` |
| `file` | Attaches files | `mediaTypes` (1 to 8, e.g. `image/*`), `maxFiles` (1 to 4, default 1) | `files`, file ids |

- **Numbers are decimal strings** (`"12.5"`: optional `-`, digits, optional `.` and digits, at most 30 characters). A data part is a protobuf `Struct` whose numbers are doubles. `step` counts from `min`, or 0.
- **`multiple`:** `min` is 1 for a required question, else 0. `max` defaults to the number of options plus one (Other counts). `0 ≤ min ≤ max`, `max ≥ 1`.
- **Dates** are calendar days, no time or zone. `min ≤ max`.
- Yes-or-no and rating are `single`. A picture choice is `single` with attachments. A client adds a search field past 8 options. Ranking is not a kind.

Options are on [their page](options.md).
