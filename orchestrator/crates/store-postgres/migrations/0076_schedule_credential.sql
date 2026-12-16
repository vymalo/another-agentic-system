-- The credential a schedule was made with (draft ADR amendment to the schedules ADR, issue #414; the design "API key
-- roles and schedule binding"). A firing has no credential of its own, so it reads this one again each time.
--
--   credential_kind  `person`: made with the person's own credential. `roles` is then the ceiling, the roles the
--                    person had when they made it. `api_key`: made with an API key; `roles` is empty, because the
--                    key holds the roles (and the scopes and the expiry), read again at each firing.
--   credential_id    the key's id when `credential_kind` is `api_key`, and only then
--
-- Every schedule made before this migration is a person's: a row made by a key before it cannot be told apart, and
-- the person reading is the safe one (its ceiling is what the key had).
--
-- The DEFAULT that fills the old rows is dropped in the same migration, so a later insert must say what it means.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE schedules
    ADD COLUMN credential_kind text NOT NULL DEFAULT 'person',
    ADD COLUMN credential_id   uuid;

ALTER TABLE schedules ALTER COLUMN credential_kind DROP DEFAULT;

ALTER TABLE schedules
    ADD CONSTRAINT schedules_credential CHECK (
        (credential_kind = 'person' AND credential_id IS NULL)
        OR (credential_kind = 'api_key' AND credential_id IS NOT NULL AND cardinality(roles) = 0)
    );

CREATE INDEX schedules_credential_id ON schedules (credential_id) WHERE credential_id IS NOT NULL;
