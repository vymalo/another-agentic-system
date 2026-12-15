-- The roles a person was last seen with (draft ADR amendment to ADR 0083), the SQLite form of
-- `store-postgres/migrations/0071_person_roles.sql`: `roles` is a JSON array of strings, sorted, each once,
-- and `seen_at` is epoch microseconds as elsewhere in this schema.

CREATE TABLE person_roles (
    owner   TEXT    NOT NULL PRIMARY KEY CHECK (owner <> '' AND length(owner) <= 254),
    roles   TEXT    NOT NULL CHECK (json_valid(roles) AND json_array_length(roles) BETWEEN 1 AND 64),
    seen_at INTEGER NOT NULL
);
