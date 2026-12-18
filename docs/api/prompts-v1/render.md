# Prompts: render

Part of [prompts (v1)](../prompts-v1.md). Vectors: [`render.json`](../examples/prompts/render.json).

`renderPrompt` writes nothing and returns `{text, revision}`. The text is the body's segments in order: literal text (escapes resolved) and, for each reference, the variable's answer by its kind:

| Kind | Renders as |
|---|---|
| `single`, `select` (one) | The chosen option's label, or the `other` words |
| `multiple`, `select` (several) | Labels in option order joined by `", "`, the `other` last |
| `text`, `longText` | The `text`, verbatim |
| `confirm` | `yes` or `no`, whatever the labels say |
| `number` | The decimal string as sent (`2.50` stays `2.50`; no `unit`) |
| `scale` | The whole number as sent |
| `date` | `YYYY-MM-DD` as sent |
| `rank` | `1. <label>; 2. <label>; ...` in the person's order |

An optional variable left unanswered (`values: []`, no `other` or `text`) renders as the empty string: no line is removed and the default is never used. There is no second pass: a value holding `{{y}}` is written as is. Nothing is trimmed. The server adds up sizes first: over `MAX_RENDERED_BYTES` is 422 `rendered_too_long` and nothing is built.

A `revision` that is not the current one is 409 `stale_revision`: the form was filled in for a body that changed. Without one, the current prompt renders and the answer says which `revision` it used.
