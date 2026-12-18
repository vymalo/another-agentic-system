# The orchestrator's configuration file: Roles and permissions (10 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `account.link` | Start the link of **one's own** external account, today GitHub (`startGithubLink`, [`links`](../links.md), [ADR 0064](../../../architecture/09-architecture-decisions.md)). It takes no scope (a link is the person's own). **No built-in role holds it, and `admin` does not imply it**; a deployment lists it for the roles it chooses, and the chart's `user` and `admin` roles list it. Listing one's links, completing the flow one began and unlinking are not gated by it, so a person whose permission is taken away can still remove what they linked. Only has an effect with a `links` section: without one `startGithubLink` is a 403 for a person who lacks the permission and a 404 for one who holds it |
