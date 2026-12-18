# Prompts: rules for the older kinds

Part of [the answer](answer.md).

The catalog leaves these to the receiver. Rules are tried in this order.

| Type | Entry members | Rules |
|---|---|---|
| `single`, `select` (one choice) | `id`, `values`, `other` only with `allowOther` | `values` a list, else `unknown`; a member not allowed: `unexpected`; nothing given and required: `required`; more than one of a value and an `other`: `too_many`; a value not a string or not an option's `value`: `not_offered`; an `other` not a string, empty or with a control character other than U+0009: `grammar`; an `other` over 500 scalar values: `too_long` |
| `multiple`, `select` with `multiple: true` | the same | `values` a list, else `unexpected`; `required`; each value an option's (`not_offered`); no value twice (`repeated`); in option order (`out_of_order`); an `other` as above; then the count of choices (values plus `other`) against `max` (`too_many`) and `min` (`too_few`). An unanswered optional question has no count |
| `text`, `longText` | `id`, `values`, `text` | `values` a list, else `unexpected`; `values` not empty: `not_offered`; no `text` and required: `required`; a `text` not a string, empty, or with a control character (`text`: any but U+0009; `longText`: any but U+0009 and U+000A): `grammar`; over 500 (`text`) or 2,000 (`longText`) scalar values: `too_long` |
