-- A person's own model keys: the row of each key and the trail of what happened to it. The key itself is
-- never here, nor a part of it, nor a hash: it is in the secrets vault, written once and read by the model
-- gateway alone. The row says which version of it the vault holds and what the last check found.
--
--   owner             the person (`UserId`). The column is named `owner`, so `orch_owner_move()` (migration
--                     0042) moves it to the identity provider's `sub` with the other tables of people
--   provider          one of the deployment's closed list (`openai`, `anthropic`, ...)
--   version           the version of the key in the vault; compared for equality only
--   state             `ready` (the gateway checked it and serves it) or `refused` (the provider said 401)
--   set_at            when the key was set, or last replaced
--   last_used_at      when a call last used it
--   models            the ids of the models the last check listed at the provider, as a JSON array of text
--   daily_cap_tokens  the most tokens the key may spend in a UTC day; NULL is no cap, the default
--
-- `model_key_events` is the trail the person sees beside the key: set, replaced, refused, deleted and
-- cap_changed, with the time. It outlives a deleted key and goes with the account.
--
-- Additive: four new tables, no change to a row of another one. Never edit an applied migration; add a new one.

CREATE TABLE model_keys (
    owner            text        NOT NULL CHECK (owner <> ''),
    provider         text        NOT NULL CHECK (provider ~ '^[a-z0-9]([a-z0-9-]{0,30}[a-z0-9])?$'),
    version          bigint      NOT NULL CHECK (version > 0),
    state            text        NOT NULL CHECK (state IN ('ready', 'refused')),
    set_at           timestamptz NOT NULL,
    last_used_at     timestamptz,
    models           jsonb       NOT NULL CHECK (jsonb_typeof(models) = 'array'),
    daily_cap_tokens bigint      CHECK (daily_cap_tokens IS NULL OR daily_cap_tokens > 0),
    PRIMARY KEY (owner, provider)
);

CREATE TABLE model_key_events (
    id       bigserial   PRIMARY KEY,
    owner    text        NOT NULL CHECK (owner <> ''),
    provider text        NOT NULL CHECK (provider ~ '^[a-z0-9]([a-z0-9-]{0,30}[a-z0-9])?$'),
    kind     text        NOT NULL CHECK (kind IN ('set', 'replaced', 'refused', 'deleted', 'cap_changed', 'offered', 'cleanup_failed')),
    at       timestamptz NOT NULL
);

-- `model_key_people` names a person to the vault by an opaque id made once and random, so that the person's own id
-- (an e-mail address, or a `sub` that `orch_owner_move()` changes) is never in a vault path or its audit log. The
-- column is named `owner`, so the owner move carries the row and the id stays the same.
CREATE TABLE model_key_people (
    owner    text NOT NULL PRIMARY KEY CHECK (owner <> ''),
    vault_id text NOT NULL UNIQUE CHECK (vault_id ~ '^[0-9a-f]{32}$')
);

-- `model_key_locks` is the lease that makes one set or delete of a person run at a time. It is a row and not a
-- database lock, so that no pooled connection sits idle in a transaction while the vault and the gateway are
-- called. `holder` is a random id of the holder, never a secret. A holder deletes its row when it is done; a
-- holder that dies leaves a row that ends by itself (`until`).
CREATE TABLE model_key_locks (
    owner text        NOT NULL PRIMARY KEY CHECK (owner <> ''),
    holder text       NOT NULL,
    until timestamptz NOT NULL
);

CREATE INDEX model_key_events_owner ON model_key_events (owner, id);
