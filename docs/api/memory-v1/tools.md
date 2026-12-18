# Memory: the three tools

Part of [A person's memory (v1)](../memory-v1.md). Each takes a JSON object and answers one; a refusal is an error result, never an empty success.

## `memory_read`

```json
{ "query": "helm", "limit": 10 }
```

Both optional. `query` filters on the text; `limit` is clamped to `1..=MAX_READ_NOTES`. The answer, **newest first**:

```json
{ "notes": [ { "id": "m-7f3a1c2e9b4d", "text": "I deploy with Helm", "savedAt": "2026-11-24T09:41:02Z", "writtenBy": "coder" } ], "total": 1, "truncated": false }
```

`writtenBy` is the member that saved it, or `person`. `truncated` is `true` when more notes matched than returned: never infer completeness from a short list.

## `memory_save`

`{ "text": "I deploy with Helm" }` stores the note **at once** and answers `{ "id": "m-…", "savedAt": "…" }`. `text` is trimmed. Empty, or over `MAX_NOTE_BYTES`, is refused. Over `MAX_NOTES` it is refused: the agent must forget something first, and the person sees the refusal step.

## `memory_forget`

`{ "id": "m-7f3a1c2e9b4d" }` answers `{ "forgotten": true }`. It is **idempotent**: an unknown id, or another person's, answers `{ "forgotten": false }`, a success, so a retry is safe and nothing says whose an id is.
