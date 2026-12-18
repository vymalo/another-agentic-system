# The orchestrator's configuration file: Roles and permissions (11 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `account.delete` | Erase **one's own** account: every thread with its files, one's own tool servers, schedules, prompts, saved teams, devices and link to GitHub, keeping only counts without a name for `account.erase.keepDays` (`deleteAccount`, [`account`](../account.md), [ADR 0098](../../../architecture/09-architecture-decisions.md)). It takes no scope. **No role holds it by default, the chart does not grant it, and `admin` does not imply it**; a deployment lists it for the roles it chooses. It never reaches another person's account: that is a 404, an administrator's included. Only has an effect with an `account.erase` section: without one `deleteAccount` is a 403 for a person who lacks the permission and a 404 for one who holds it |
