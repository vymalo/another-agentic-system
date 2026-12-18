# `orch-ports`: API keys and seen roles

Part of the [`orch-ports` README](README.md).

**`ApiKeys` (ADR 0083).** The keys a person made for themselves: SHA-256 digest, last four characters, name, scopes, two times. No column holds a key.

- `insert` removes the person's expired keys, counts the rest and refuses past the cap. `revoke` deletes.
- `find` reads a good key by digest and returns the maker, the maker's roles and the scopes; the authenticator uses it. `find_by_id` reads a good key by id, for a schedule made with a key.
- `touch` records a use only when the last one is stale.
- `roles_mode` is `snapshot` or `follow` (`ApiKeyRolesMode`). A `follow` key keeps no roles and reads the maker's from `PersonRoles`.
- `MemoryApiKeys`, `api_keys_conformance!`; `PgApiKeys` and `SqliteStore` implement it.

**`PersonRoles`.** The roles a person was last seen with on their own credential, for a key that follows its maker (a key call carries no roles).

- `record` replaces the set. It writes only when there is no row, the set changed, or the last write is at or before `stale_before`. An empty set is never written.
- `current` reads; `erase_person` deletes. `normalise_roles` sorts, deduplicates and bounds a set (64 roles, 256 bytes each).
- `MemoryPersonRoles`, `person_roles_conformance!`; `PgPersonRoles` and `SqliteStore` implement it.
