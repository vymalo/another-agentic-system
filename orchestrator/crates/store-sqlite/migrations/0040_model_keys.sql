-- A person's own model keys, the SQLite form of Postgres migration 0087: the row of each key and the trail of
-- what happened to it. The key itself is never here, nor a part of it, nor a hash. See
-- `store-postgres/migrations/0087_model_keys.sql` for what each column means.
--
--   models      the ids of the models the last check listed, as a JSON array of text
--   *_at        microseconds since the Unix epoch, like every time of this store
--
-- Additive: three new tables. Never edit an applied migration; add a new one.

CREATE TABLE model_keys (
    owner            TEXT    NOT NULL CHECK (owner <> ''),
    provider         TEXT    NOT NULL CHECK (provider <> '' AND length(provider) <= 32),
    version          INTEGER NOT NULL CHECK (version > 0),
    state            TEXT    NOT NULL CHECK (state IN ('ready', 'refused')),
    set_at           INTEGER NOT NULL,
    last_used_at     INTEGER,
    models           TEXT    NOT NULL CHECK (json_valid(models) AND json_type(models) = 'array'),
    daily_cap_tokens INTEGER CHECK (daily_cap_tokens IS NULL OR daily_cap_tokens > 0),
    PRIMARY KEY (owner, provider)
) WITHOUT ROWID;

CREATE TABLE model_key_events (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    owner    TEXT    NOT NULL CHECK (owner <> ''),
    provider TEXT    NOT NULL CHECK (provider <> '' AND length(provider) <= 32),
    kind     TEXT    NOT NULL CHECK (kind IN ('set', 'replaced', 'refused', 'deleted', 'cap_changed', 'check_failed', 'cleanup_failed')),
    at       INTEGER NOT NULL
);

-- `model_key_people` names a person to the vault by an opaque id made once and random; see the Postgres migration.
CREATE TABLE model_key_people (
    owner    TEXT NOT NULL PRIMARY KEY CHECK (owner <> ''),
    vault_id TEXT NOT NULL UNIQUE CHECK (length(vault_id) = 32 AND vault_id NOT GLOB '*[^0-9a-f]*')
) WITHOUT ROWID;

CREATE INDEX model_key_events_owner ON model_key_events (owner, id);
