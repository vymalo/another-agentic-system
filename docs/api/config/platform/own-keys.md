# Every key: ownKeys

A person's own model keys ([ADR 0137](../../../architecture/09-architecture-decisions.md)). A person adds a key of a model provider. Their own chats and Kombis then call the provider on it, at their own cost. **Absent is off**: every procedure answers 404 `model_keys_off`, and `--print-config` prints nothing of it. The section does not need `cloudAgents`: a person's own chats use a key first. It needs the orchestrator's own leaf (`leaf.source`) and `auth.jwt.userClaim: sub` (or the edge's stamp). Each mistake is exit 78 naming its key.

No key is in this file. The orchestrator writes a person's key to the vault and cannot read it back. The model gateway reads it there and calls the provider.

| Key | Meaning |
|---|---|
| `providers` | 1 to 16 provider names, unique: 1 to 32 characters of `a-z`, `0-9` and `-`. The gateway has an adapter and a fixed host for each. A person names no address |
| `vault.address` | the vault's address, an `https` URL with a host and no user name, password, query or fragment |
| `vault.caFile` | a file of PEM certificates the vault's certificate is checked against, besides the system's roots. Read at start |
| `vault.mount`, `vault.pathPrefix` | the KV v2 mount (default `secret`) and the path under it (default `people`) |
| `vault.kubernetesMount`, `vault.authRole` | the Kubernetes auth method's mount (default `kubernetes`) and the role the pod logs in as. The role may write and delete, and may not read or list |
| `vault.serviceAccountTokenFile`, `vault.timeoutSecs` | the token file read at each login, and the seconds a request may take (1 to 10, default 10). The limit keeps one call of a list shorter than the lease it holds |
| `gateway.url` | the gateway's internal listener, an `http` or `https` URL with a host and no user name, password, query or fragment. It follows the rule of the connection of a model call: the internal API carries no key, every call is signed, and the network policy limits the port |
| `gateway.audience` | **required.** The name every signed call is bound to. It must equal the gateway's own `identity.signedAgents.audience`: the gateway refuses a call that names another, and the address does not say it |
| `gateway.caFile` | PEM certificates the gateway's certificate is checked against. Read at start |
| `offersPerHour` | how many keys a person may offer in an hour (default 10) |
| `lockWaitSecs` | how long a set or a delete waits for the person's other one (default 5) |
| `allowInsecure` | allows an `http://` vault address in a development stack. Refused when `server.environment` is `production`. The chart never sets it |

Every call to the gateway is signed with the orchestrator's own leaf. A process with no valid leaf sends nothing, and the orchestrator refuses to start with `ownKeys` and no `leaf.source`. Every role builds the service, a worker too. Every row the dispatcher sends to an agent goes through the check that an own model is its owner's alone, whatever put it there. A stop and a follow are the two that send nothing new. A message, a mention, a team turn and a verifier pass it as well. A process with no key service could only skip that check, so it refuses a run on an own model instead.

Turning `ownKeys` off keeps people's keys in the vault and the rows. A provider dropped from `providers` shows as `off` in a person's list, with no model offered, and the person may still delete it. While `ownKeys` is off, an account that holds a key is not erased. The same holds for a clean-up owed on a key, and for a key the person once set and deleted. The erase stops with a retryable error and says why in the log. Turn the section on again to finish it. A person who never held a key is erased as usual.
