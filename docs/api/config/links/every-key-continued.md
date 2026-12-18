# The orchestrator's configuration file: links (1 of 6)

[All parts](../links.md)

## Every key (continued)

### `links`

*Built 2026-12-12 ([ADR 0064](../../../architecture/09-architecture-decisions.md), slice 3 of 4, the first part).* The accounts a person may link to their own. Today that is GitHub. The section is optional. **Without it nothing can be linked.** `listMyLinks` then says `available: false`, and the other procedures of the links answer 404.

A person authorizes the GitHub App in their browser. The orchestrator seals the tokens in the store that [`secrets`](../every-key-continued-2.md) names. A coder can then ask GitHub whether the person may touch a repository. The section needs `secrets`. It does not need `userToolServers`. A process that serves routes (`all`, `control-plane`) builds the flow. A `worker` builds nothing for it, and only reads the link rows to tell an agent which account a person linked.

The App is the same one the coder uses. The orchestrator holds its client secret, and the coder holds its private key. In the App's settings, keep "Expiring user authorization tokens" on. A token that does not expire is refused, and the link is not made.

| Key | Type, default | When |
|---|---|---|
| `links.github.clientId` | 1 to 128 characters, no space or control character | now |
