# Commands: the card and activation

Part of [A2A extension: commands (v1)](../commands-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/commands/v1",
 "required": false,
 "params": {"commands": [
   {"name": "explain", "description": "Explains a file."},
   {"name": "review", "description": "Reviews a change.", "argumentHint": "<repo>"}
 ]}}
```

| Param | Meaning |
|---|---|
| `commands` | Required. A non-empty array of objects. |
| `name` | Required. What a message invokes: not empty, no whitespace, no leading `/`. adam's shape is `[a-z0-9_-]`; the contract fixes no alphabet beyond that. |
| `description` | Required. Not blank. For the person to read (untrusted card text, drawn as text). |
| `argumentHint` | Optional. Shown after the name in the composer (`<repo>`). Absent when the command takes nothing. |

`required` stays `false`. The list should be sorted by name, each once; if not, a client sorts and keeps the **first** entry of a name. Unknown members are ignored.

The card is read on every capabilities request, never cached, and fails closed. The extension is used when the URI matches exactly and `params` are well formed. Bad `params` (an empty list, a bad entry, a name with whitespace or a leading `/`) mean the card does not list it. Then the [capabilities document](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document) has no key and the web draws no menu.
