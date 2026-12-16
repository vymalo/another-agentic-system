# API keys as credentials

An API key lets a script call the orchestrator as a person, with fewer rights than that person. A person makes a key with the `ApiKeyCreate` component ([contract](trusted-components-v1.md#7-apikeycreate)). This page says how the orchestrator accepts one.

Keys work wherever the process keeps a key store, which is every process that serves routes. There is no setting to turn them on. A person can only make one when a role holds `apikey.create`, and no role does by default.

## Send a key

```http
GET /api/threads HTTP/1.1
Authorization: Bearer ak_<43 characters>
```

A key is a bearer credential beside the OAuth token. A key needs no DPoP proof, and the orchestrator ignores a `DPoP` header sent with one. The scheme `DPoP` never carries a key.

## What a key may do

A key acts as the person who made it, with the roles the person chose at creation ([see below](#the-roles-of-a-key)), cut to the key's scopes. Each scope is the name of a permission.

- A key holds a permission only if its scopes name it **and** one of its roles grants it.
- A key never holds `apikey.create`, `account.delete` or `tools.user.add`, even if a scope names one.
- A key cannot make, list or revoke keys. Those calls answer 403.
- A key ends at its own `expires_at`. A stream opened with a key ends no later.
- A change to the person's roles does not reach a `snapshot` key. Revoke the key to take its rights away. A `follow` key follows the change.
- A key is not a signing client and attests no statement, because it carries no token subject.

## The roles of a key

`createApiKey` takes `roles`. The person chooses it in the client's card. The agent's hints for the card never carry it.

| `roles` | The key acts with |
|---|---|
| `snapshot` (the default) | the roles the maker had when the key was made, kept with the key |
| `follow` | the maker's **current** roles, read at each use |

`createApiKey` and `listMyApiKeys` say the mode in `rolesMode` (`snapshot` or `follow`). Any other value of `roles` is a 400.

A scope must still be a permission the maker holds when the key is made. In both modes the key is cut to its scopes on every call. A `follow` key holds no scope the maker's current roles no longer grant.

**How a `follow` key reads the roles.** The orchestrator keeps no roles of its own. Each request the maker makes with their **own** credential records the roles it carried, at most once an hour unless the set changed. A request made with a key never records. A credential that carries no roles never records. A `follow` key reads the last set recorded. A role removed at the identity provider is gone from the key at the maker's next request.

**How old is too old.** `auth.followRoles.maxAgeHours` (default 168, from 1 to 720) is how old the record may be. A `follow` key used when the record is older, or when there is none, is refused with the same 401 as a revoked key. It works again once the maker makes a request. A person who never signs in again loses their `follow` keys after that time. `listMyApiKeys` answers the limit as `followRolesMaxAgeHours`, so a client can name it. The member is absent where the deployment keeps no roles.

**Where it is off.** A deployment with no `auth.jwt.rolesClaim` cannot know roles. There `createApiKey` with `follow` answers 422 `follow_roles_unavailable`, and `snapshot` works as before.

## What a refusal says

| Case | Answer |
|---|---|
| Revoked, expired, never made, not shaped like a key, or a `follow` key whose maker was not seen within `auth.followRoles.maxAgeHours` | 401, `WWW-Authenticate: Bearer realm="orchestrator", error="invalid_token"`, detail `the API key is not valid` |
| The key store cannot be reached | 503 with `Retry-After: 5` |
| The key lacks the permission for the call | 403, as for any person who lacks it |

The 401 is the same for every bad key, so it never says whether a key once existed. The orchestrator checks the shape first: a request that cannot hold a key never reaches the store. A deployment that keeps no keys treats `ak_…` as any other token it cannot verify.

## How a key is kept

The store holds the SHA-256 digest of the key, never the key. Each key has 256 random bits, so a plain digest is enough. The store also holds the roles mode and the scopes. It holds the kept roles of a `snapshot` key. A `follow` key keeps none. It holds the time of the last use.

The orchestrator records the last use at most once an hour for each key. A failure to record it never fails the request.

## Schedules made with a key

A schedule made with a key records the key's id and keeps no roles. Each firing reads the key again, with its roles, scopes and expiry, so the schedule is never wider than the key. See [schedules](schedules-v1.md#firing). Revoking a key stops its schedules (`stoppedReason: "key_gone"`), and a schedule whose key expired stops at its next firing (`key_expired`). See [stopping](schedules-v1/stopping.md).
