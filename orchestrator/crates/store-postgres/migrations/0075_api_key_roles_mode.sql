-- How an API key gets its roles (draft ADR amendment to ADR 0083; the design "API key roles and schedule binding").
--
--   roles_mode  `snapshot` (the default): the key acts with the roles its maker carried when it was made, kept in
--               `roles` (migration 0067). `follow`: the key acts with its maker's current roles, read at each use
--               from `person_roles` (migration 0071); `roles` is then empty. Every key made before this migration is
--               a snapshot key, so its behaviour does not change.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE api_keys
    ADD COLUMN roles_mode text NOT NULL DEFAULT 'snapshot'
        CONSTRAINT api_keys_roles_mode_check CHECK (roles_mode IN ('snapshot', 'follow')),
    ADD CONSTRAINT api_keys_follow_keeps_no_roles CHECK (roles_mode = 'snapshot' OR cardinality(roles) = 0);
