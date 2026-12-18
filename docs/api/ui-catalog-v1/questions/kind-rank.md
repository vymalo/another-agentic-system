# Version 7: rank and the members of a kind

| `type` | The person | Members (the rest of the kind's members are refused) | The answer's `values` |
|---|---|---|---|
| `rank` | puts the options in order, best first | `options`: 2 to 12, each `value`, `label`, optionally `description`, `icon`, `recommended`, **no `image`**; `default`: every option's `value` once, as a list: the order the list **starts** in, never an answer by itself | **every** option's `value` once, in the person's order: `["c", "a", "b"]` |

Every kind also has `id`, `question`, `help` and `required` (**`true` when absent**). A member belongs to its kind: `yesLabel` on a `number` or `step` on a `date` is refused, and so is a kind's member on any of the six older types (`step` on a `single`, `unit` on a `text`). None of the five has `multiple`, `allowOther`, `min` or `max`; only `rank` has `options`. A `default` is **a string** for `confirm`, `number`, `scale` and `date` and **a list** for `rank`: a one-element list on a `number` is a refused question.
