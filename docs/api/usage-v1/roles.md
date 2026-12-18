# Usage: who does what


- **Agent:** lists the extension. When a request activated it, it sends one **call report** after each model call. At the end it sends the **totals** in the task's metadata, with the **sandbox** its commands used.
- **Orchestrator:** activates it only when the live card lists it. Logs each valid call report once (`model_usage`), attributed to the agent or the sub-agent step it names. Logs the totals (`model_usage_total`). Projects both to AG-UI. An invalid report, or an invalid `sandbox` alone, is dropped and counted. It never fails a task over one.
- **Screen:** a ring shows how full the **latest** call's context is (`inputTokens / contextWindow`). On demand it shows the totals per model, then the month ([usage in the conversation](6-the-conversations-month.md)).
