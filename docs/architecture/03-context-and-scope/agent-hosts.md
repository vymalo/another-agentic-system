# Agent hosts

The system does not care where an agent runs. Back to [Context and scope](../03-context-and-scope.md).

| Host | What it adds |
|---|---|
| **adam-coder** | The default agent, shown as **Adam** (ADR 0049). An A2A 1.0 agent that clones a repository, works on a branch, runs the checks, pushes and opens a pull request. It is the first entry of `AGENTS_FILE`; the orchestrator has no code path for it. Image about 2.9 GB, `linux/amd64` (ADR 0014). |
| **another-agentic-platform** | Versioned agent services, release channels, scale-to-zero, per-run worktrees, a credential broker. When a target comes from the platform, **release selection** uses its A2A extension (ADR 0008). |
| **kagent** | Declarative agents on Kubernetes over A2A 1.0. See [kagent](kagent.md). |
| Anything else | Any A2A server. |
