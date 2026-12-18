# Prompts: references

Part of [prompts (v1)](../prompts-v1.md). Vectors: [`references.json`](../examples/prompts/references.json).

The body is text with references: `{{id}}`, where `id` is a variable's id, `[A-Za-z0-9_.:-]{1,64}`, case sensitive. It is read left to right, one scalar value at a time, keeping its UTF-16 offset:

1. `\` followed by `{{` is an escape: a literal `{{`, reading continues after the braces. Any other `\` is literal. So `\{{x}}` is the text `{{x}}`, and `\\{{x}}` is a literal `\` and the escape: the text `\{{x}}`.
2. An unescaped `{{` MUST be followed by an id and exactly `}}`. Anything else is `bad_reference` with `at: "body"` and `offset`, the UTF-16 offset of that `{{`: `{{ x }}`, `{{}}`, `{{x}`, `{{x`, `{{{x}}}`, nested `{{a{{b}}}}`, a 65-character id, `{{café}}`.
3. A lone `}}`, a `{x}` and a lone `{` are literal.
4. An id may be used any number of times.

A body reads into segments: literal text with escapes resolved, and references. `references.json` gives a string per literal (adjacent literals are one) and `{"ref": "id"}` per reference, or the error.

Once the variables are valid: the first reference whose id is no variable is `undeclared_variable` (`at: "body"`, `offset`). Then the first variable, in order, that no reference uses is `unused_variable` (`at: "variables.<i>"`).
