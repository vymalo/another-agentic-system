# Rules JSON Schema cannot say, for the kinds

Checked by the web's validator (the whole surface refused, rule `schema`, the reason naming the question) and by the agent before it asks. They hold for a Choices of any version, on top of [version 5's](choices-rules.md):

- a kind takes no `options` (except `rank`: 2 to 12, none with an `image`) and none of `multiple`, `allowOther`, `min`, `max`. A member of one kind is not on another;
- `minValue` is at most `maxValue`, `step` is above zero, `minDate` is at most `maxDate` and both are real days, `to` is above `from`, and a `scale` has a `to`;
- a `default` has the shape of its kind (a string, or for `rank` a list); the same value in the other shape is a refused question;
- every `default` is an answer the kind accepts under [the receiving rules](../answers/receiving.md). That means inside the bounds, on the step, a real day, `yes` or `no`, every option once. A `rank` without a `default` starts in the order of its options.

The `invalid-questions` cases in [vectors](../answers/vectors.md) are questions every one of these rules refuses.
