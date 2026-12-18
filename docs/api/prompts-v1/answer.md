# Prompts: the answer

Part of [prompts (v1)](../prompts-v1.md). Vectors: `render.json`; the catalog's [`vectors`, `whole-answers` and `invalid-questions`](../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer).

`renderPrompt` takes `{revision?, answers}`. `answers` is the [Choices answer](../ui-catalog-v1/4-in-the-log/choices-answers.md#choices-answers): exactly one entry per variable, once each, in variable order, each `{id, values, other?, text?}`. A `note` is refused: a prompt has no free-input box. The server never repairs an answer (no trimming, clamping, sorting or default) and names the first failing rule:

- The whole answer first: `answers` missing or not a list: `unknown` (`question: "*"`). A `note`: `unexpected` (`*`); entries that are not the variables once each in order: `unknown` (`*`).
- Then each variable in order; the error names `question` (its id) and `rule`.

The five newer kinds (`confirm`, `number`, `scale`, `date`, `rank`) follow [the catalog's table](../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer). The [older kinds](answer-rules.md) are written here.

`unexpected` is a member the entry may not have (`other` without `allowOther`, `text` on a choice question). The rule names are a closed list: `unknown`, `unexpected`, `required`, `too_many`, `too_few`, `not_offered`, `repeated`, `out_of_order`, `too_long`, `grammar`, `below_min`, `above_max`, `off_step`, `not_a_permutation`. A decimal is compared exactly (never a float); a date is a real calendar day.
