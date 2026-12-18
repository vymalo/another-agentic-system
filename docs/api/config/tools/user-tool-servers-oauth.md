# Every key: userToolServers OAuth

| Key | Type, default |
|---|---|
| `userToolServers.oauth.clientName` | 1 to 80 characters of one line, not blank; `another-agentic-system`. The name an authorization server shows on its consent page, sent in dynamic registration (RFC 7591) and written in the Client ID Metadata Document. **Say what the orchestrator is** (`Acme Chat`), never a person, team or server: anyone with `tools.user.add` can send a person a link to authorize a server of their own, and this name is what the person reads before consenting |
