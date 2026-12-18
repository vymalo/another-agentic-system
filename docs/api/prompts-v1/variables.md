# Prompts: the variables

Part of [prompts (v1)](../prompts-v1.md). Vectors: [`prompts.json`](../examples/prompts/prompts.json) and the catalog's [`invalid-questions`](../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer).

A variable is a question of the `Choices` schema of the UI catalog, version 8 ([schema](../ui-catalog-v1/the-choices-schema-as-the-catalog-holds-it/1-the-catalog-continued.md#the-choices-schema-as-the-catalog-holds-it)), with these differences, each a `bad_variable`:

- `images`, `show` and an option's `image` are refused (no surface or thread files), and so are `min` and `max` on a one-choice question.
- Every `id` is unique and names its reference.
- Every text a person reads (`question`, `help`, an option's `label` and `description`, `yesLabel`, `noLabel`, `unit`, `fromLabel`, `toLabel`) has no control character at all, tab and line break included, and no bidirectional control or separator ([text rules](text-rules.md#text-a-person-reads)). A text `default` has no bidirectional control or separator.

`required` is `true` when absent, for every kind. A `default` seeds a client's form; the server never substitutes it. An integer member (`min`, `max`, `from`, `to`) is any JSON number with an in-range integer value: `5`, `5.0` and `5e0` are 5; `5.5`, a string or an out-of-range number is refused.

`bad_variable` carries `at`: `variables.<i>`, plus `.<member>` or `.options.<j>.<member>` when one is to blame. The members each [kind takes](variable-kinds.md) and [which rule is tried first](variable-rules.md).
