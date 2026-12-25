# The access-tier cap

A role's `maxTier` ([ADR 0061](../../../architecture/09-architecture-decisions.md), [access tier](../../access-tier-v1/roles.md)) is one of `plan`, `edits`, `auto`, `bypass`, in order of how much an agent does alone. A message from a person whose roles allow no more than `auto` that names `bypass` is refused **422** before anything is written.

- It is a **ceiling, not a permission**, so it is not in `permissions`. It is refused (exit 78 naming the key) on a role that does not hold `agent.invoke`. A value outside the four is exit 78.
- Absent: no cap. The built-in `user` and `admin` may pick any tier the agent honours; a deployment that wants `bypass` to be opt-in caps its roles.
- For one agent the cap is that of the roles that let the person invoke **that** agent. For a person's own cloud agent, which no role names, every role that holds `agent.invoke` counts. A role that cannot invoke it lifts nothing, and one of those roles without a cap leaves them none.
- A person with a cap who names no tier is sent under the highest tier the agent offers. That tier is not above the lower of its default and the cap.
- `GET /api/me` says the cap as `maxTier`, a hint for the screen over the roles that hold `agent.invoke` at all (absent when there is none).
