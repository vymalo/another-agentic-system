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

A key acts as the person who made it. It carries the roles that person had **when they made it**, cut to the key's scopes. Each scope is the name of a permission.

- A key holds a permission only if its scopes name it **and** one of the kept roles grants it.
- A key never holds `apikey.create`, `account.delete` or `tools.user.add`, even if a scope names one.
- A key cannot make, list or revoke keys. Those calls answer 403.
- A key ends at its own `expires_at`. A stream opened with a key ends no later.
- A change to the person's roles does not reach a key they already made. Revoke the key to take its rights away.
- A key is not a signing client and attests no statement, because it carries no token subject.

## What a refusal says

| Case | Answer |
|---|---|
| Revoked, expired, never made, or not shaped like a key | 401, `WWW-Authenticate: Bearer realm="orchestrator", error="invalid_token"`, detail `the API key is not valid` |
| The key store cannot be reached | 503 with `Retry-After: 5` |
| The key lacks the permission for the call | 403, as for any person who lacks it |

The 401 is the same for every bad key, so it never says whether a key once existed. The orchestrator checks the shape first: a request that cannot hold a key never reaches the store. A deployment that keeps no keys treats `ak_…` as any other token it cannot verify.

## How a key is kept

The store holds the SHA-256 digest of the key, never the key. Each key has 256 random bits, so a plain digest is enough. The store also holds the kept roles, the scopes and the time of the last use.

The orchestrator records the last use at most once an hour for each key. A failure to record it never fails the request.
