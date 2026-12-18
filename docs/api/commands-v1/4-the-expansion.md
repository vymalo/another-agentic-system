# Commands: 4. The expansion

Part of [commands (v1)](../commands-v1.md).

The agent substitutes into its own template once and never rereads the result. Nothing is executed or fetched, except a remote command's text.

| In the template | Becomes |
|---|---|
| `$ARGUMENTS` | the argument text, trimmed: what followed the name, not split |
| `$1` … `$9` | the arguments split on whitespace, with double quotes respected. `"a b"` is one argument, the quotes are dropped, `""` is empty, and an open quote runs to the end. A missing argument is empty. A digit after the number is literal, so `$10` is `$1` then `0`. |
| `$$` | one literal `$`, so `$$1` is the text `$1` |
| any other `$` | literal |

Bounds, refused as `invalid params`:

| Bound | Value |
|---|---|
| arguments | at most 4 KiB (4096 bytes, trimmed) |
| expansion | at most 32 KiB (32768 bytes) |
| an expansion | never blank: a template that expands to no text is refused ("it needs arguments") |

Every line of the result that begins as a form's answer is marked `(typed)`, a template's own line included, so an argument can never pass for a person's click on a form.

Where it happens, and remote commands: [expansion in practice](where-it-happens.md).
