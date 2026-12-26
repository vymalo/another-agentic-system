# API keys as credentials

An API key lets a script call the orchestrator as a person, with fewer rights than that person. A person makes a key with the `ApiKeyCreate` component ([contract](trusted-components-v1/api-key-create.md)). This page says how the orchestrator accepts one.

Keys need no setting. A person can make one only when a role holds `apikey.create`; no role does by default.

## Send a key

```http
GET /api/threads HTTP/1.1
Authorization: Bearer ak_<43 characters>
```

`/mcp` takes a key the same way.

A key is a bearer credential beside the OAuth token. A key needs no DPoP proof; a `DPoP` header sent with one is ignored, and the scheme `DPoP` never carries a key.

## What a key may do

A key acts as the person who made it. It has the roles the person chose at creation ([the roles of a key](api-keys/roles.md)), cut to the key's scopes. Each scope is the name of a permission, or a part of the person's [memory](#memory).

- A key holds a permission only if its scopes name it **and** one of its roles grants it.
- A key never holds `apikey.create`, `account.delete` or `tools.user.add`, even if a scope names one.
- A key cannot make, list or revoke keys. Those calls answer 403.
- A key cannot share a [Kombi](shared-cloud-agents-v1.md) or accept an invitation to one (403).
- A key ends at its own `expires_at`. A stream opened with a key ends no later.
- A change to the person's roles does not reach a `snapshot` key: revoke it. A `follow` key follows the change.
- A key is not a signing client and attests no statement, because it carries no token subject.

## Memory

A scope may also name what the key reads of its maker's [memory](memory-v1.md), where the deployment has memory on:

- `memory.read:person`: every note of the person, and what every agent [learned](memory-v1/lessons.md) with them.
- `memory.read:agent/<id>`: the notes that agent wrote for them, and what it learned with them.
- `memory.read:project/<id>`: what the agents of a [shared project](shared-projects-v1/memory.md) learned in it.
- `memory.read:thread/<id>`: what was noted and learned in one chat.

It needs no permission of the maker, because they read the same themselves. A project or a chat they do not read is refused when the key is made. The key reads it no more once they lose it. `memory.read:person` holds nothing of a project. A key reads them only with `memory_search` at `/mcp`
([the tools](../../orchestrator/crates/surface-mcp/docs/memory.md)). Every other call about memory answers 403 to a key.

## More

- [The roles of a key](api-keys/roles.md)
- [Refusals, storage and schedules made with a key](api-keys/refusals.md)
