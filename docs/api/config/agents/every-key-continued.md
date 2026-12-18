# The orchestrator's configuration file: agents (1 of 15)

[All parts](../agents.md)

## Every key (continued)

### `agents`

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `agents.file` | path; required unless `agents.registry.url` is set | `AGENTS_FILE` | now. The file's format (`{id, name, aliases?, transport?, cardUrl?, tokenEnv?, agent?, gate?}`) gains `aliases`, a list of other names of the agent ([ADR 0049](../../../architecture/09-architecture-decisions.md)); a file without it is read as before |
| `agents.file`: `wire` of an `a2a` entry | `compact` (default) or `a2a` | — | now (ADR 0126). `compact` calls an agent of ours on the compact signed wire. The call is signed with the orchestrator's own leaf (see [`leaf`](leaf.md#leaf)). Every call carries the person's stamp: `caller` (`sub`, `device`, `kind` as the edge stamped them), `thread` and `iat`, and the person's signed prompt as `envelope`. A `compact` agent takes no `tokenEnv`: startup refuses the pair, and a process with no `leaf` sends it nothing. `a2a` is standard A2A with an optional bearer, for an agent that is not ours. A person who did not come through the edge has `device: ""` and `kind: "unknown"`; the agent's check needs only `sub`. |
| `agents.localConcurrency` | ≥ 1, `4`; a build without the feature `agent-local` refuses the key (78) | `AGENT_LOCAL_CONCURRENCY` | now |
