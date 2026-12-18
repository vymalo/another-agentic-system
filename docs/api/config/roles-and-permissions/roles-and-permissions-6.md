# The orchestrator's configuration file: Roles and permissions (6 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `artifact.read` | Download the files of a thread. Over the person's own threads (it is its own permission: `thread.read` alone does not give files) |
| `admin` | **Operational and content-free** ([ADR 0039](../../../architecture/09-architecture-decisions.md)): it gates nothing today beyond what `user` has, and is reserved for endpoints that show no thread content and no personal data beyond counts. It never reaches a person's thread, file or listing. `GET /api/me` lists it. **With a `signup` section it also lets an operator issue, list and revoke the invitations** of [the sign-up gate](../../signup.md), and passes the gate itself so that an operator is not locked out. **With a `killSwitch` section it also lets an operator block and unblock a person** ([the kill switch](../../kill-switch.md)), and passes that check too; the list shows the e-mail addresses the operator named, and no one else's data |
