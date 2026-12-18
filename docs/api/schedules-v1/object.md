# Schedules (v1): the object

Part of [A person's schedules (v1)](../schedules-v1.md); the state fields are on [their page](state-fields.md).

| Member | Meaning |
|---|---|
| `id` | `s-` and 12 characters of `a-z0-9` |
| `source` | Who keeps the clock: `orchestrator`, or `agent` ([agent-kept](agent-kept.md)) |
| `agent`, `prompt` | The agent and the words sent as the person's message |
| `timetable` | `{kind: "cron", cron, zone}` or `{kind: "at", at}` ([timetables](timetables.md)) |
| `createdAt`, `nextDue`, `lastFired` | RFC 3339. `nextDue` is absent once spent. For `source: "agent"` they are the agent's own |
| `threadId` | The firings' thread, absent until the first firing |
| `credential` | `{kind: "person"}` or `{kind: "api_key", id}` ([credential](credential.md)) |
