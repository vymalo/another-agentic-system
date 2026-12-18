# The client of a thread and of a job

The orchestrator records the kind (`x-edge-kind`) and the device (`x-edge-device`) of a stamped request. The thread keeps the client of the request that created it; each job keeps that of the message that started it. The kind is `phone`, `desktop`, `web` or `agent`; any other word is recorded as absent, never as the text that came.

The kind goes on the `user_message` and the job's usage events (`clientKind`). It also goes into the usage ledger, `getMyUsage`'s `clients`, `Thread.clientKind` and the request's trace span (`client_kind`). Two counters of `/metrics` count it: `threads_created_total{client}` and `user_messages_total{client}` (`unknown` for no kind).

The device is personal data. The app picks it once per install and the edge binds it to the person's account (*verified 2026-12-03*). For `agent` it is a run's id (*unverified*: that certificate is a proposal). The orchestrator keeps it in the thread's job ledger only: no event, export, API answer, span or metric carries it. A request that did not come through the edge records no client, and neither does a token in `jwt_or_edge`.

```yaml [orchestrator.yaml]
auth:
  mode: jwt_or_edge
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [orchestrator]
    userClaim: sub
  roles:
    orchestrator: { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.delete, artifact.read], scope: own, agents: ["*"] }
  defaultRole: orchestrator
```
