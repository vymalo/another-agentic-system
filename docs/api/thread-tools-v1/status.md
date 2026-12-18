# Thread tools: status and decisions

Every tool defined here is built on the orchestrator's side ([the tools](the-tools.md#the-tools)). So are the token and the endpoint. The tools are `get_ui_catalog`, `turn_output`, the servers a person attaches (and their relay, a person's own included), `ask_agent`, and `request_upload` while uploads are offered ([uploads](../uploads-v1/request-upload.md)). The tools proposed by [memory](../memory-v1.md) and [windows](../windows-v1.md) are those pages' own and planned.

**Run against the real agent image:** `dev/tools-e2e.sh`, `dev/mentions-e2e.sh` and `dev/user-tools-relay-e2e.sh` passed on the then pinned adam. No run on the current pin was checked, and no `dev/` scenario runs `request_upload`.

**Decided in:** the status notes of [ADR 0023](../../architecture/09-architecture-decisions.md) (endpoint, token, refetch), [ADR 0024](../../architecture/09-architecture-decisions.md) (relay) and [ADR 0026](../../architecture/09-architecture-decisions.md) (`ask_agent`); the pattern is [ADR 0008](../../architecture/09-architecture-decisions.md).
