# A person's prompt library (v1): The variables, part 8

Part 8 of [A person's prompt library (v1): The variables](the-variables.md).

- the **whole answer** first: `answers` missing or not a list: `unknown` (`question: "*"`); a `note` member: `unexpected` (`*`); the entries are not the
  variables, once each, in order (an entry that is not an object, a missing, extra, repeated or reordered id): `unknown` (`*`);
- then **each variable, in order**, the first rule that fails (below). The error says `question`, the variable's id, and `rule`.

The rules of the **five newer kinds** (`confirm`, `number`, `scale`, `date`, `rank`) are those of
[the catalog's table](../ui-catalog-v1/receiving-an-answer.md#receiving-an-answer) and its 133 vectors. The older types are written here, since the catalog leaves them to
the receiver:

Next: [part 9](the-variables-9.md).
