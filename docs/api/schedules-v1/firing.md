# Schedules: one firing

Part of [a person's schedules (v1)](../schedules-v1.md), [refusals](refusals.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: one firing
  participant W as Worker
  participant S as Schedule store
  participant O as Orchestrator
  W->>S: schedules due now
  W->>O: read the credential again
  alt key gone or expired
    W->>S: stop (key_gone, key_expired)
  else roles stale, or blocked and not admin
    W->>S: record lastRefusal, no claim
  else
    W->>S: claim, only while active and armed for the time read
    W->>O: send the prompt as the person
    alt forbidden
      W->>S: stop (permission_lost)
    else refused
      W->>S: record lastRefusal, arm next time
    else sent
      W->>S: clear lastRefusal
    end
  end
```
