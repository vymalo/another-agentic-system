# A person's prompt library (v1): The variables, part 2

Part 2 of [A person's prompt library (v1): The variables](the-variables.md).

- **the type `images` is refused**, and so is **`show`** and an option's **`image`**: each needs a surface or a thread's files, which a prompt has neither of;
- **`min` and `max` are refused on a question that takes one choice** (the catalog does not say; a prompt is stricter);
- every variable's `id` is unique among the variables (the catalog's rule) and is the name of its reference;
- **every text a person reads is text a prompt may have**: `question`, `help`, an option's `label` and `description`, `yesLabel`, `noLabel`, `unit`,
  `fromLabel` and `toLabel` have **no control character at all** (a line break and a tab included) and no bidirectional control or separator
  ([above](../prompts-v1.md#text-a-person-reads)); a `default` of a `text` or `longText` question has no bidirectional control or separator either. (A database that keeps
  a variable as JSON cannot hold U+0000, so a store that accepted it would answer a retryable-looking 503 for what no retry can save.)

Next: [part 3](the-variables-3.md).
