-- An API key becomes a credential (ADR 0083, issue #430): the authenticator reads the table of `0061_api_keys.sql`.
--
--   roles         the roles the maker's credential carried when the key was made, as the identity provider
--                 spelled them. The key acts as these roles cut to its `scopes`. A role is never a secret.
--   last_used_at  when a use of the key was last recorded, or NULL. Written at most once an hour per key, so a
--                 busy key costs one write an hour and not one per request.
--
-- Keys made before this migration have no roles: they act as a person with no role, which is the default role
-- or nothing. Nothing accepted them until now, so no deployment relies on one.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE api_keys
    ADD COLUMN roles        text[]      NOT NULL DEFAULT '{}'
        CONSTRAINT api_keys_roles_len CHECK (cardinality(roles) <= 64),
    ADD COLUMN last_used_at timestamptz;
