-- The API keys a person made for themselves (ADR 0083, `ApiKeyCreate`): the SQLite form of
-- `store-postgres/migrations/0060_api_keys.sql`, which has the reasons for each column.
--
-- A key is NEVER kept: only the SHA-256 digest of it and its last four characters.
-- Revoking deletes the row. Times are microseconds since the epoch, as in the other tables.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE api_keys (
    id         TEXT    NOT NULL PRIMARY KEY,
    owner      TEXT    NOT NULL CHECK (owner <> ''),
    name       TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 80
                                       AND name NOT GLOB '*[' || char(1) || '-' || char(31)
                                                          || char(127) || '-' || char(159) || ']*'),
    scopes     TEXT    NOT NULL CHECK (length(scopes) BETWEEN 1 AND 4200),
    digest     TEXT    NOT NULL CHECK (length(digest) = 64 AND digest NOT GLOB '*[^0-9a-f]*'),
    last4      TEXT    NOT NULL CHECK (length(last4) = 4),
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL CHECK (expires_at > created_at),
    CONSTRAINT api_keys_digest_key UNIQUE (digest)
);

CREATE INDEX api_keys_owner_idx ON api_keys (owner, created_at DESC);
