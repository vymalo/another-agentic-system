# The answer: Choices answers

The answer comes back as an A2UI action (ADR 0013): `userAction = {name, surfaceId, sourceComponentId, timestamp, context}`, where `name` is the Choices' `action.event.name` (default `"answer"`) and `sourceComponentId` its id.

```json
{"context": {
  "answers": [
    {"id": "db", "values": ["pg"]},
    {"id": "auth", "values": [], "other": "Keycloak"},
    {"id": "name", "values": [], "text": "Quokka"}
  ],
  "note": "Before Friday, please"
}}
```

| Member | Meaning |
|---|---|
| `answers` | one entry per question, **in question order**, answered or skipped (empty `values`) |
| `answers[].id` | the question's `id` |
| `answers[].values` | the chosen options' `value`s in the **order of the options**, never of the clicks; empty for a typed question. The kinds: one yes or no, decimal, whole number or date as a string; a `rank`: **every** option's value in the **person's order** |
| `answers[].other` | the person's own words, at most 500; only with `allowOther` and "Other" on |
| `answers[].text` | the words of a `text` (500) or `longText` (2,000) question, when any |
| `note` | the form's `freeInput` words (at most 2,000), when there are any |
