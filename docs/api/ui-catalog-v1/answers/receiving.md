# Receiving an answer

The orchestrator relays an answer unread ([actions](../../agui/actions.md)). The asking **agent must validate every answer again**, whatever the client claims. The first failing rule is the reason. **Rules are tried in table order**, the whole answer first and then each question. A rank `["a", "a", "d"]` with no option `d` fails `not_offered`, not `not_a_permutation`.

| Rule | A receiver refuses when |
|---|---|
| `unknown` | the answers are not exactly the form's questions, once each, in order (one the form lacks, a missing or repeated one, another order), or `answers` is missing, or an entry's `values` is not a list |
| `unexpected` | an entry of one of the five kinds has a member other than `id` and `values` (`other`, `text` refused whatever they hold), or the context has a member beyond `answers` and `note`, or a `note` with no `freeInput` |
| `required` | `values` is empty and the question is required (`true` when absent) |
| `too_many` | `values` has more than one value (not a `rank`) |
| `not_offered` | `confirm`: not `yes` or `no`; `rank`: a value that is no option |
| `grammar` | `number`, `scale`, `date`: not [the grammar](../questions/decimal-and-date.md) (a real day included), **or not a string** (`[250.5]`); `confirm` and `rank` refuse a non-string as `not_offered` |
| `below_min` | `number` below `minValue`, `scale` below `from`, `date` before `minDate` |
| `above_max` | `number` above `maxValue`, `scale` above `to`, `date` after `maxDate` |
| `off_step` | `number` not on its `step` |
| `not_a_permutation` | `rank`: not every option exactly once |
