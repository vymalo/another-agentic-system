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
-- Additive: two new tables, no change to a row of another one. Never edit an applied migration; add a new one.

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
    kind     text        NOT NULL CHECK (kind IN ('set', 'replaced', 'refused', 'deleted', 'cap_changed')),
    at       timestamptz NOT NULL
);

CREATE INDEX model_key_events_owner ON model_key_events (owner, id);
