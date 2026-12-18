# Suggestions

Part of [web — chat surface](../README.md).

*Added 2026-11-28 ([ADR 0035](../../docs/architecture/09-architecture-decisions.md), its amendment of that day, ANR-1407).* After a
job's final answer (`done` or `blocked`) the orchestrator's own model writes at most three things the person could say next,
from the conversation's last exchange only. They are a card of their own, scoped to the job:
`ACTIVITY_SNAPSHOT{messageId: "suggestions-<job>", activityType: "vymalo.suggestions", content: {job, suggestions, at}}`
(at most three strings of at most 80 characters each). The model answers after the job's end, so the card normally arrives in a
producer-initiated run of its own that holds it and closes at once; a run that holds nothing else is no turn.

Continued: [suggestions-2](suggestions-2.md).
