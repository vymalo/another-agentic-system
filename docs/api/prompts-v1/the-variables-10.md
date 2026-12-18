# A person's prompt library (v1): The variables, part 10

Part 10 of [A person's prompt library (v1): The variables](the-variables.md).

| Type | Entry members | Rules, in this order |
|---|---|---|
| `text`, `longText` | `id`, `values`, `text` | `values` a list, `unexpected`; `values` is not empty: `not_offered`; no `text` and required: `required`; a `text` that is not a string, is empty, or has a control character (a `text` question: any but U+0009; a `longText`: any but U+0009 and U+000A): `grammar`; over 500 (`text`) or 2,000 (`longText`) scalar values: `too_long` |

`unexpected` is a member other than the entry's allowed ones (`other` without `allowOther`, `text` on a choice question, `other` or `text` on a newer kind).
**The rule names are a closed list:** `unknown`, `unexpected`, `required`, `too_many`, `too_few`, `not_offered`, `repeated`, `out_of_order`, `too_long`,
`grammar`, `below_min`, `above_max`, `off_step`, `not_a_permutation`. A decimal is compared exactly (a scaled integer, never a float); a date is a real
calendar day.

## Render

[Vectors: `render.json`](../examples/prompts/render.json)

Next: [part 11](the-variables-11.md).
