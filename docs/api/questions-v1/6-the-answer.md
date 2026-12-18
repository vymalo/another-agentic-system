# Questions: 6. The answer

Part of [questions (v1)](../questions-v1.md).

The client answers a set once, with all its questions. There are three outcomes.

**Answered.** One entry per question, in any order:

```json
{
  "askId": "ask-7f3a",
  "answers": [
    { "id": "venue", "choices": ["ilomba"], "description": "Half the team asked for the beach." },
    { "id": "activities", "choices": ["beach", "falls"], "other": "Football on the beach" },
    { "id": "day", "value": "2026-11-20" },
    { "id": "budget", "value": "45000" },
    { "id": "notes", "skipped": true },
    { "id": "guests", "files": ["file-<thread>-<sha256>"] }
  ]
}
```

**Not now.** The person skips the whole set. The run goes on, and the agent decides without the answers.

```json
{ "askId": "ask-7f3a", "skipped": true }
```

**Sent back to dig deeper.** The person pressed Dig deeper on an option whose `explore` is `investigate` ([section 9](9-explore.md)). `answers` holds the drafts so far, which may be incomplete. The agent may offer them again in its next set.

```json
{
  "askId": "ask-7f3a",
  "investigate": { "question": "venue", "option": "framotel" },
  "answers": [{ "id": "day", "value": "2026-11-20" }]
}
```

The members of [an entry](answer-entry.md).
