# Usage: the members of `sandbox`, part 2

Part 2 of [Usage: the members of `sandbox`](sandbox-members.md).

- it is not an object;
- `environment` is missing, not a string, or not one of the three words;
- `usage` is not an array or has more than 8 entries;
- an entry is not an object or lacks `commands` or `milliseconds`;
- a count is not a whole number in range (a negative, a fraction such as `1.5`, a string).

`null` is the same as absent. Unknown members of `sandbox` and its entries are ignored.

An invalid `sandbox` is dropped on its own. The `totals` beside it are valid tokens, so the orchestrator takes them, logs them without a `sandbox` and counts the drop. A fault in the newer member never loses the tokens. Invalid totals are dropped whole.
