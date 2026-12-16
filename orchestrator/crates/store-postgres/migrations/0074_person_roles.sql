-- The roles a person was last seen with (draft ADR amendment to ADR 0083: an API key that follows its maker
-- reads them). One table of its own, beside the log: no event records a role set, a fork does not inherit
-- it, an export does not carry it.
--
-- Roles arrive with each call a person makes with their OWN credential (a token with a roles claim); the
-- orchestrator stores none otherwise. A key call carries none, so a key that follows its maker needs the last
-- set seen. A call made with a key never writes here, and a credential that carries no roles never does
-- either: absence is not "no roles".
--
--   owner     the person (`UserId`), as `threads.owner` is; named `owner`, so `orch_owner_move()`
--             (migration 0042) moves it with the other tables of people
--   roles     the whole set as the identity provider spelled the roles the policy knows, sorted, each once,
--             1 to 64 names of at most 256 bytes; each write REPLACES it
--   seen_at   when the set was last written. A write that changes nothing is skipped for an hour, so this is
--             at most about an hour behind the person's last call
--
-- The row is erased with the account (ADR 0098).
--
-- Never edit an applied migration; add a new one.

CREATE TABLE person_roles (
    owner   text        NOT NULL CHECK (owner <> '' AND char_length(owner) <= 254),
    roles   text[]      NOT NULL CHECK (cardinality(roles) BETWEEN 1 AND 64),
    seen_at timestamptz NOT NULL,
    CONSTRAINT person_roles_pk PRIMARY KEY (owner)
);
