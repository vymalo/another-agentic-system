# Questions (v1): the set

Part of [A2A extension: questions (v1)](../questions-v1.md).

## 3. The question set

The agent pauses with state `input-required`. Its status message holds two parts, in order. The **text part** is readable alone: the title and numbered questions, for a client that ignores the data part. The **data part** has media type `application/vnd.vymalo.questions+json`:

```json
{"v": 1, "askId": "ask-7f3a", "title": "Before I book the offsite",
 "questions": [
  {"id": "venue", "kind": "single", "prompt": "Which venue?",
   "options": [{"id": "ilomba", "label": "Ilomba Lodge", "description": "Beach, 12 rooms", "recommended": true},
               {"id": "framotel", "label": "Hotel Framotel"}]},
  {"id": "day", "kind": "date", "prompt": "Which day?", "min": "2026-11-16", "max": "2026-11-27"},
  {"id": "budget", "kind": "number", "prompt": "Budget per person", "min": "20000", "step": "5000", "unit": "EUR"}]}
```

| Member | Rule |
|---|---|
| `v` | `1`; any other value refuses the set |
| `askId` | Assigned by the agent: 1 to 64 of letters, digits, `- _ . :`; unique in the task |
| `title`, `intro` | Optional. Plain one-line text of 1 to 80 characters; Markdown up to 2 KiB |
| `questions` | 1 to 8, with unique `id`s |

A question has `id` (as `askId`), `kind` (a closed list: another kind refuses the set) and `prompt` (plain one line, 1 to 200). It may have `description` (Markdown, 2 KiB) and `required` (default `true`). It also has its kind's members. A member of another kind refuses the set.

More: [kinds](kinds.md), [options](options.md).
