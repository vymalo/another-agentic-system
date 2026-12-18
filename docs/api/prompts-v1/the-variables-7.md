# A person's prompt library (v1): The variables, part 7

Part 7 of [A person's prompt library (v1): The variables](the-variables.md).

**The permission.** A write whose **resulting** audience is not empty needs **`prompts.share`** (`getMe` lists it for a holder): no role holds it by
default and `admin` does not imply it. So an `updatePrompt` that leaves a share in place (it names no `audience`, and the prompt is shared) by a person
who no longer holds it is a **403 `forbidden`**: only `audience: []` and `deletePrompt` are accepted from them. Unsharing and deleting need nothing.

## The answer

[Vectors: `render.json`; the catalog's `vectors`, `whole-answers` and `invalid-questions`](../ui-catalog-v1/receiving-an-answer.md#receiving-an-answer)

The request of `renderPrompt` is `{revision?, answers}`. `answers` is the [Choices answer](../ui-catalog-v1/4-in-the-log.md#choices-answers) of the prompt's variables:
**exactly one entry per variable, once each, in variable order**, each `{id, values, other?, text?}`. A prompt has no free-input box, so a request with a
`note` is refused. The server **never repairs** an answer (no trimming, no clamping, no sorting, no default) and says the **first** rule that fails:

Next: [part 8](the-variables-8.md).
