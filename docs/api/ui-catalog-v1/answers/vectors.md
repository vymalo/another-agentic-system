# Conformance vectors for answers

Each case is a question, the `values` of its answer, and the rule a receiver answers (`null`: accepted). A receiver and a client's check both pass them; the web's tests and the mock's receiver read this block, and a test fails when a case is deleted: the block holds **133 cases**.

The JSON is in [`vectors.json`](../../examples/ui-catalog/v1/vectors.json).

Whole answers (`whole-answers`: a form, the context an action carries, and the first refusal as `[question id, rule]`, `*` for the whole answer, `null` for none; `freeInput` says whether the form has a free box):

The JSON is in [`whole-answers.json`](../../examples/ui-catalog/v1/whole-answers.json).

Questions every rule of [kind rules](../questions/kind-rules.md) refuses (`invalid-questions`; a client refuses the surface, rule `schema`, and an agent does not send them):

The JSON is in [`invalid-questions.json`](../../examples/ui-catalog/v1/invalid-questions.json).
