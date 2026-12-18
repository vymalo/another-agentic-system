# A2A extension: UI catalog (v1): Version 7: more kinds of question (7 of 12)

[All parts](../version-7-more-kinds-of-question.md)

#### Rules JSON Schema cannot say

Checked by the web's validator (a refusal of the whole surface, rule `schema`, whose reason names the question and says what
to change) and by the agent before it asks. They hold for a Choices of any version, on top of
[version 5's](../1-the-catalog/version-5-questions-with-a-title-a-descripti.md#version-5-questions-with-a-title-a-description-and-typed-options):

- a kind takes no `options` (except `rank`, which takes 2 to 12, none with an `image`), and none of `multiple`, `allowOther`,
  `min` and `max`; a member of one kind is not on another;
- `minValue` is at most `maxValue`, `step` is above zero, `minDate` is at most `maxDate` and both are real days, `to` is above
  `from`, and a `scale` has a `to`;
- a `default` has the shape of its kind (a string, or for `rank` a list); the same value in the other shape is a refused question;
- every `default` is an answer the kind accepts under [the rules below](../receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer): inside the bounds, on the step, a
  real day, `yes` or `no`, every option once. A `rank` without a `default` starts in the order of its options.

The cases of [`invalid-questions`](../receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer) below are questions every one of these rules refuses.
