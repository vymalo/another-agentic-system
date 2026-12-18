# The orchestrator's configuration file: Roles and permissions (18 of 18)

[All parts](../roles-and-permissions.md)

- **A cap on the access tier** ([ADR 0061](../../../architecture/09-architecture-decisions.md),
  [`access-tier-v1.md`](../../access-tier-v1/7-the-orchestrator.md#8-roles-and-the-web)). A role may carry `maxTier`, one of `plan`, `edits`, `auto`, `bypass` (in
  that order of how much an agent does alone): a message from a person whose roles allow no more than `auto` that names `bypass` is
  refused with **422** before anything is written. Absent, there is no cap: the built-in `user` and `admin` may pick any tier the agent
  honours, and a deployment that wants `bypass` to be something it opts into caps its roles. It is a ceiling and not a permission,
  so it is not listed in `permissions`, and it is refused on a role that does not hold `agent.invoke`. For one agent the cap is
  that of the roles that let the person invoke **that** agent (their `agents` name it); a role that cannot invoke it lifts nothing.
  A person with a cap who names no tier is not left to the agent's default: the message is sent under the highest tier the agent
  offers that is not above the lower of its default and the cap. `GET /api/me` says the person's cap as `maxTier` (a hint for the
  screen, over the roles that hold `agent.invoke` at all, absent when there is none):
