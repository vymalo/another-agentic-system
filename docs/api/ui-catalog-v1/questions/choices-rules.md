# Choices: limits, rules and drawing

| Limit | Value |
|---|---|
| Questions in a form | 8 |
| Options in `single` or `multiple` | 2 to 12 |
| Options in `select` | 2 to 50 |
| Pictures in `images` | 2 to 16 |
| Options in `text` or `longText` | none |

Rules JSON Schema cannot say. The web's validator and the agent (before it asks) check them. A breach refuses the whole surface, rule `schema`, the reason naming the question:

- question ids are unique in a Choices; option values are unique within a question;
- the option counts above; a picture on every option of an `images` question and on no other;
- `type: "single"` does not go with `multiple: true`, nor `type: "multiple"` with `multiple: false`; a typed question has no `multiple`, `allowOther`, `min` or `max`;
- every `default` is an option value (one, unless several may be chosen); `min` is at most `max`, which is at most the number of choices;
- an option's picture is the `sha256` of a **kept file of this thread** with `preview: "image"`. Otherwise the whole surface is refused, rule `artifact`, as for an [`Image`](../components/image.md).

**Drawing.** `single` is radio buttons (`radiogroup`) and `multiple` checkboxes. `select` is an ARIA 1.2 combobox: it filters by label and subtitle, arrows move, Enter chooses, chips show when `multiple`. `images` is a grid of tiles (the whole tile is the target). `text` and `longText` are a box and a text area. A required question holds the button until answered. A reached `max` stops further choices. A form stops taking input once the person has acted after it: [answered forms](../answers/answered-forms.md).
