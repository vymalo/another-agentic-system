# A person's prompt library (v1): The variables, part 11

Part 11 of [A person's prompt library (v1): The variables](the-variables.md).

`renderPrompt` writes **nothing** and returns `{text, revision}`. The text is the body's segments, in order: literal text as it is (escapes resolved), and
for each reference **the variable's answer, written by its kind**:

| Kind | Renders as |
|---|---|
| `single`, `select` (one choice) | the chosen option's **label**, or the `other` words |
| `multiple`, `select` with several | the labels in the order of the options joined by `", "`, then the `other` last |
| `text`, `longText` | the `text`, verbatim |
| `confirm` | `yes` or `no`, whatever the labels say |
| `number` | the decimal string as sent (`2.50` stays `2.50`; the `unit` is not written) |
| `scale` | the whole number as sent |
| `date` | `YYYY-MM-DD` as sent |
| `rank` | `1. <label>; 2. <label>; ...` in the person's order |

Next: [part 12](the-variables-12.md).
