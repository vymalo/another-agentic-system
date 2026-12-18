# Token usage: events

An agent that lists `usage/v1` ([`usage-v1.md`](../../usage-v1.md), ADR 0056) reports the tokens of each model call and its task's totals. The log keeps them as `model_usage` and `model_usage_total`; the consumer reads them as two `CUSTOM` events and the run's `usage`. Token counts are not the transcript: no message, no activity.

![Calls, totals and the run's usage](usage.svg)

- **`vymalo.usage`**, one per `model_usage`. `value` is the event's data (fields in [metadata keys](../schemas/metadata.md)) with `by` (who spent the tokens) and `at`.
  - `by` is `{kind: "ask", name: <the asked agent>}` for a path holding an `ask-<n>`.
  - `{kind: "subagent", name: <the step's label>}` for the nearest sub-agent step of the path.
  - Otherwise `{kind: "agent", name: <the agent>}`.
- It goes under the subagent the path names while open (a sub-agent step's `sub-step-<seq>` or an ask's `sub-ask-<n>`), else the agent's invocation, else the run. Labels and numbers only.
- **No run of its own.** A report on a thread that waits or is finished is folded and says nothing. An active thread's run is open already (a log that begins with usage opens it).
