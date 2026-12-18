# Thread search: limits and errors

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

| Part | Rule |
|---|---|
| the body | One JSON object with only `q` (string, required), `limit`, `cursor`, `archived` and `branches`. Any other member (there is no `owner`), a member twice, a body that is not an object, or a lone surrogate in a string is 400 `bad_request`. `null` is a value, not an absent member: `"limit": null` is 400 `bad_request`. |
| `limit` | Threads per page, a JSON integer literal from 1 to 50, default 20. `20.0` and `2e1` are not integers, and a number out of range is 400 `bad_request`. |
| `cursor` | A position, not a capability: the `next` of the page before, a rank and a thread id. It is checked against the terms and the `archived` and `branches` of the request, not the text of `q` (`zebra` and `ZEBRA!!` have the same terms). It carries no authority, because the owner filter applies to whoever sends it. A cursor that does not decode to a valid position, or whose terms and filters differ, is 400 `bad_cursor`, even when the query keeps no term. A server SHOULD refuse a rank outside 0 to 2 and an id that is not a lower-case hyphenated UUID. |
| `archived`, `branches` | `exclude`, `only`, `include` for the first; `include` for the second. Anything else is 400 `bad_request`. |

The statuses are on [their own page](error-statuses.md), and [which error wins](error-order.md).
