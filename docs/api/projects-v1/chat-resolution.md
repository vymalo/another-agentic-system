# Projects: what a chat is run with

Part of [Projects (v1)](../projects-v1.md). Vectors: [`resolution.json`](../examples/projects/resolution.json).

A chat starts from the project's values.

1. **Model server:** the chat's, then the project's, then the agent's (owner's row 26). The project's layer is its list's first id (proposed, [open](../../architecture/09-architecture-decisions.md)); a chat with no project has none. A model alias ([`model-pick-v1.md`](../model-pick-v1.md)) is the agent's own choice.
2. **Instructions:** the project's `instructions`, then each repository's `AGENTS.md` (else `CLAUDE.md`) in repository order. The text grants no tool and no tier ([adam-rs ADR 0044](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0044-paged-tools-a-stable-prompt-prefix-a-plan-skills-commands-and-project-context.md), decision 10, unverified here). How it reaches the agent is unverified and [open](../../architecture/09-architecture-decisions.md).
3. **Access tier** of a message:
   - the ceiling is the lowest of the role's cap (`maxTier`, [access tier](../access-tier-v1.md)) and `tier.ceiling`; absent means no cap;
   - a named tier above the role's cap is refused as before; then one above `tier.ceiling` is 422 `tier_above_project`;
   - a message naming none goes under `tier.default` lowered to the ceiling, else under the ceiling, else as [ADR 0061](../../architecture/09-architecture-decisions.md) says.
4. **Agent:** the one the message or a mention names, else `defaultAgent`, else the deployment's.
