# The orchestrator's configuration file: userToolServers (5 of 15)

[All parts](../usertoolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `userToolServers.egress.allowHttp` | boolean, `false`. Also take `http` URLs: for a development stack whose server runs on a local port. **Refused when `server.environment` is `production`** (the file is refused whether the feature is on or off, so a file copied from staging is heard of at once): a person's credential would travel in the clear. A process that has it on says so in a warning | — | now |
| `userToolServers.oauth.clientName` | 1 to 80 characters of one line, not blank; `another-agentic-system`. The name of this orchestrator as an authorization server shows it to the person on its consent page: sent when a client is registered dynamically (RFC 7591) and written in the Client ID Metadata Document. **Say what the orchestrator is** (for example `Acme Chat`), never a person, a team or a server: anybody who holds `tools.user.add` can send a person the link to authorize a server of their own, and this name is what the person reads before they consent. Nothing that names the owner or the server is sent to an authorization server ([ADR 0046](../../../architecture/09-architecture-decisions.md), slice 4c review) | — | now |
