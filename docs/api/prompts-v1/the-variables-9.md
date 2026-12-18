# A person's prompt library (v1): The variables, part 9

Part 9 of [A person's prompt library (v1): The variables](the-variables.md).

| Type | Entry members | Rules, in this order |
|---|---|---|
| `single`, `select` (one choice) | `id`, `values`, and `other` only with `allowOther` | `values` is a list, else `unknown`; a member not allowed, `unexpected`; nothing given (no `values`, no `other`) and required: `required`; more than one of a value and an `other`: `too_many`; a value that is not a string or not an option's `value`: `not_offered`; an `other` that is not a string, is empty or has a control character (any but U+0009, as for a `text` question): `grammar`; an `other` over 500 scalar values: `too_long` |
| `multiple`, `select` with `multiple: true` | the same | `values` a list, `unexpected`; `required`; each value an option's (`not_offered`); **no value twice** (`repeated`); **in the order of the options** (`out_of_order`); an `other` as above; then the number of choices (the values and the `other`) against `max` (`too_many`) and `min` (`too_few`); an unanswered optional question has no count to check |

Next: [part 10](the-variables-10.md).
