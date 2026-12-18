# Usage: who does what


- **Agent:** lists the extension. When a request activated it, sends one **call report** after each model call and the **totals** in the task's metadata at the end, with the **sandbox** its commands used.
- **Orchestrator:** activates it only when the live card lists it. Logs each valid call report once (`model_usage`), attributes it to the agent or the sub-agent step it names, logs the totals (`model_usage_total`) and projects both to AG-UI. An invalid report, or an invalid `sandbox` alone, is dropped and counted. It never fails a task over one.
- **Screen:** a ring showing how full the **latest** call's context is (`inputTokens / contextWindow`), and on demand the totals per model, then the month ([usage in the conversation](6-the-conversations-month.md)).
