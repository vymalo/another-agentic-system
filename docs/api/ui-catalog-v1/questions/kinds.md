# Version 7: more kinds of question

Version 7 changes `Choices` only, by adding five **kinds**, five more values of a question's `type`: a yes or no (`confirm`), a number (`number`), a point on a short scale (`scale`), a calendar day (`date`) and a list to put in order (`rank`). The other six types are untouched. An agent asks with them when the thread's catalog is **version 7 or more** or the `type` is in the `enum` of its `Choices` schema ([degradation](../answers/degradation.md)). `rank` is [on the next page](kind-rank.md).

| `type` | The person | Members (the rest of the kind's members are refused) | The answer's `values` |
|---|---|---|---|
| `confirm` | answers yes or no | `yesLabel`, `noLabel` (1 to 40 characters; "Yes" and "No" when absent); `default`: `"yes"` or `"no"`, **the safe answer**, chosen before the person touches anything (a string, never a list) | `["yes"]` or `["no"]`, whatever the labels say |
| `number` | types a number | `minValue`, `maxValue`, `step` (decimal strings: [the grammar](decimal-and-date.md)); `unit` (1 to 20, shown beside the box); `default` (a decimal string) | one decimal string: `["12.5"]` |
| `scale` | picks a point on a run of whole numbers | `from` (0 or 1; 1 when absent), `to` (2 to 10, **required**, above `from`); `fromLabel`, `toLabel` (1 to 60); `default` (a whole number as a string) | one whole number as a string: `["4"]` |
| `date` | picks a day | `minDate`, `maxDate` (`YYYY-MM-DD`); `default` (a date) | one date: `["2026-12-15"]` |
