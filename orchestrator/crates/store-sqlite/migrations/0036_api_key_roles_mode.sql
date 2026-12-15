-- How an API key gets its roles (draft ADR amendment to ADR 0083): the SQLite form of
-- `store-postgres/migrations/0072_api_key_roles_mode.sql`, which has the reasons.
--
-- `roles_mode` is `snapshot` or `follow`; a `follow` key keeps no roles (`roles` is `[]`).
--
-- Never edit an applied migration; add a new one.

ALTER TABLE api_keys ADD COLUMN roles_mode TEXT NOT NULL DEFAULT 'snapshot'
    CHECK (roles_mode IN ('snapshot', 'follow'));
