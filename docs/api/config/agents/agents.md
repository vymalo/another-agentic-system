# Every key: agents

| Key | Type, default | Replaces |
|---|---|---|
| `agents.file` | path; required unless `agents.registry.url` is set. An entry is `{id, name, aliases?, transport?, cardUrl?, tokenEnv?, agent?, gate?, wire?, sandbox?}`; `aliases` ([ADR 0049](../../../architecture/09-architecture-decisions.md)) are other names of the agent | `AGENTS_FILE` |
| `agents.file`: `wire` of an `a2a` entry | `compact` (default) or `a2a` ([ADR 0126](../../../architecture/09-architecture-decisions.md)). `compact` calls an agent of ours on the compact signed wire: the call is signed with the orchestrator's own [leaf](leaf.md) and carries the person's stamp (`caller` with `sub`, `device`, `kind` as the edge stamped them; `thread`; `iat`) and the person's signed prompt as `envelope`. A `compact` agent takes no `tokenEnv` (startup refuses the pair); a process with no `leaf` sends it nothing. `a2a` is standard A2A with an optional bearer, for an agent that is not ours. A person who did not come through the edge has `device: ""` and `kind: "unknown"`; the agent's check needs only `sub` | none |
| `agents.file`: `sandbox` of an entry | The shape of the card's [`params.sandbox`](../../usage-v1/card.md), for an agent whose card declares none; a card that declares wins. An unknown key or a bad value stops startup. Agents found through a registry have none ([sandbox limits](../../limits/sandbox.md)) | none |
| `agents.localConcurrency` | ≥ 1, `4`; a build without the feature `agent-local` refuses the key (78) | `AGENT_LOCAL_CONCURRENCY` |
