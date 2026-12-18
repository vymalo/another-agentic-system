# Every key: userToolServers

People can add **MCP servers of their own**: a URL and how to authenticate. The orchestrator calls them for the person with a credential it keeps ([ADR 0046](../../../architecture/09-architecture-decisions.md)). The deployment's [`toolServers`](tool-servers.md) stay and a person's are added on top. **Off unless `enabled: true`**: otherwise nothing is built or opened, the keys of `secrets` are only checked, and nothing changes. Adding a server also needs the permission [`tools.user.add`](../roles/permissions-granted.md). The section is **checked on or off** (a typo is heard now), except the rule about `toolServers` ids. It is read once at startup; **setting `enabled` back to `false` stops every lease of a person's server** at once. What the broker may be tuned to (lease and flow lifetimes, timeouts, response size) has no key: the defaults of [`orch-credential-broker`](../../../../orchestrator/crates/credential-broker/README.md) stand.

| Key | Type, default |
|---|---|
| `userToolServers` | the section; absent: off, and `--print-config` prints nothing of it |
| `userToolServers.enabled` | boolean, `false`. When `true`, **no `toolServers[].id` may start with `u-`** (a startup error naming the key: a person's server ids do, and the two must never meet in the relayed name `<id>__<tool>`) |
