# The network-tier cap

A role's `maxNetworkTier` ([ADR 0062](../../../architecture/09-architecture-decisions.md), [network tier](../../network-tier-v1/8-roles-and-the-web.md)) is `offline`, `allow-list` or `open`, in order of how much network they give. It follows the rules of [the access-tier cap](access-tier-cap.md):

- It is a ceiling, not a permission. On a role that does not hold `agent.invoke`, or with another value, the service does not start (exit 78 naming the key).
- Absent: no cap. The built-in `user` and `admin` have none.
- A message that names a tier above it is refused **422**, and nothing is written.
- `GET /api/me` says it as `maxNetworkTier`, a hint for the screen.

It has an effect only on an agent whose card lists `network-tier/v1`. It is not passed to an agent another agent asks, or to one the person mentions ([why](../../network-tier-v1/6-sub-agents-nothing-is-passed-down.md)).
