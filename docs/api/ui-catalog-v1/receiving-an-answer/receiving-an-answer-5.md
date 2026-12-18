# A2A extension: UI catalog (v1): Receiving an answer (5 of 5)

[All parts](../receiving-an-answer.md)

The cases below are the contract's conformance vectors: each is a question, the `values` of its answer, and the rule a receiver
answers (`null`: accepted). A receiver and a client's own check both pass them (the web's tests, the mock's receiver and a test
of this page read this block, and a test fails when a case is deleted: the block holds **133 cases**).

The JSON is in [`vectors.json`](../../examples/ui-catalog/v1/vectors.json).

Whole answers (`whole-answers`: a form, the context an action carries, and the first refusal as `[question id, rule]`, `*` for the whole answer, `null` for none; `freeInput` says whether the form has a free box):

The JSON is in [`whole-answers.json`](../../examples/ui-catalog/v1/whole-answers.json).

Questions every rule of [Rules JSON Schema cannot say](../version-7-more-kinds-of-question/rules-json-schema-cannot-say.md#rules-json-schema-cannot-say) refuses (`invalid-questions`; a client refuses the surface, rule `schema`, and an agent does not send them):
