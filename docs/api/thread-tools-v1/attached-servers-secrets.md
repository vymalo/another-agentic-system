# Thread tools: icons and credentials of attached servers

Part of [who may attach](attached-servers-attach.md).

- **Icons are `data:` URIs from configuration only.** The relay never fetches an icon and drops those an upstream offers (open question 38).
- **Credentials** live in configuration and environment, by reference, in no A2A message, event, outbox row or log line. The upstream sees `Authorization: Bearer …` only on the orchestrator's own request.

[The relay's tools](relay-tools.md), [the step of a call](relay-step.md), [errors of a call](relay-errors.md). [The relay as built](as-built.md).
