# API keys: refusals, storage and schedules

Part of [API keys](../api-keys.md).

## What a refusal says

| Case | Answer |
|---|---|
| Revoked, expired, never made, not shaped like a key, or a `follow` key whose maker was not seen within `auth.followRoles.maxAgeHours` | 401, `WWW-Authenticate: Bearer realm="orchestrator", error="invalid_token"`, detail `the API key is not valid` |
| The key store cannot be reached | 503 with `Retry-After: 5` |
| The key lacks the permission for the call | 403, as for any person who lacks it |

The 401 is the same for every bad key, so it never says whether a key existed. The shape is checked first, so a request that cannot hold a key never reaches the store.

## How a key is kept

The store holds the SHA-256 digest of the key (256 random bits, so a plain digest is enough), never the key. It also holds the roles mode, the scopes, the kept roles of a `snapshot` key, and the last use, recorded at most hourly. A failure to record it never fails the request.

## Schedules made with a key

A schedule made with a key records the key's id and keeps no roles. Each firing reads the key again, with its roles, scopes and expiry, so the schedule is never wider than the key. See [schedules](../schedules-v1/firing.md). Revoking a key stops its schedules (`stoppedReason: "key_gone"`), and a schedule whose key expired stops at its next firing (`key_expired`). See [stopping](../schedules-v1/stopping.md).
