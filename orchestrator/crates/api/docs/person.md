# A person's links, keys and devices

All are procedures; their handlers stay unmounted (ADR 0133). Bodies are read without serde's messages: every refusal is a fixed sentence, no secret is echoed. Every answer is `no-store`.

## Links (ADR 0064): `src/links.rs`, `tests/links.rs`

`listMyLinks`, `startGithubLink`, `completeGithubLink`, `deleteGithubLink`. `start` is limited to ten a minute per person per process. `complete` and `delete` run in their own task, so a hang-up leaves no half-done link. `AppError::Link`: 404 (`unknown_flow`, not configured), 409 `account_taken`, 422 (`redirect_not_listed`, `no_refresh_token`, `authorization_refused`), 503 with `Retry-After`.

## API keys (ADR 0083): `src/api_keys.rs`, `tests/api_keys.rs`

`listMyApiKeys`, `createApiKey`, `revokeApiKey`. The key is in the answer of `createApiKey` and nowhere else; `listMyApiKeys` adds `followRolesMaxAgeHours` where roles are kept. Codes: `api_keys_disabled` 404, `too_many_api_keys` 409, `scope_not_grantable` and `follow_roles_unavailable` 422, `api_keys_unavailable` 503.

`Authorization: Bearer ak_…` goes to `App::authenticate_api_key` (`src/auth.rs`): bad key 401 `invalid_token` with one fixed detail, store down 503, no DPoP proof ([contract](../../../../docs/api/api-keys.md), `tests/api_key_auth.rs`). `require_identity` also calls `App::record_person_roles` for a person's own credential, never a key's. Its failure does not fail the request (`tests/person_roles.rs`).
