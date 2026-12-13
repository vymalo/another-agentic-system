-- The API keys a person made for themselves (ADR 0083, `ApiKeyCreate`). One table of its own, beside the log:
-- no event records a key, a fork does not inherit it, an export does not carry it.
--
-- A key is NEVER kept. The application makes 32 random bytes, shows them once in the answer of the call that
-- made them, and keeps only their SHA-256 digest and the last four characters. No column can hold a key.
--
--   id          the key's id (not secret): what a person revokes it by
--   owner       the person (`UserId`), as `threads.owner` is; named `owner`, so `orch_owner_move()`
--               (migration 0042) moves it with the other tables of people
--   name        what the person calls it, 1 to 80 characters, no control character
--   scopes      the permissions it holds, separated by one space (a scope has no space): 1 to 4,200 characters
--   digest      64 lowercase hexadecimal characters, the SHA-256 of the key; unique
--   last4       the key's last four characters
--   created_at  when it was made
--   expires_at  when it stops being good; never absent, and after created_at
--
-- Revoking deletes the row. The insert takes away the owner's expired keys and counts the rest in one
-- transaction under the owner's advisory lock, so the cap holds with many writers.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE api_keys (
    id         uuid        NOT NULL,
    owner      text        NOT NULL CHECK (owner <> ''),
    name       text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80
                                           AND name !~ '[\u0001-\u001f\u007f-\u009f]'),
    scopes     text        NOT NULL CHECK (char_length(scopes) BETWEEN 1 AND 4200),
    digest     text        NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    last4      text        NOT NULL CHECK (char_length(last4) = 4),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL CHECK (expires_at > created_at),
    CONSTRAINT api_keys_pk PRIMARY KEY (id),
    CONSTRAINT api_keys_digest_key UNIQUE (digest)
);

CREATE INDEX api_keys_owner_idx ON api_keys (owner, created_at DESC);
