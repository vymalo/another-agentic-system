-- Who linked which external account (ADR 0064, decision 4; slice 3a of #279), the SQLite form of
-- Postgres migration 0057. One table beside the log: no event records a link, a fork does not inherit
-- it and deleting a thread erases nothing of it. See `store-postgres/migrations/0057_account_links.sql`
-- for what each column means; only what SQLite states differently is said here.
--
-- A link holds NO SECRET: the tokens are sealed in the secret store and the authorization that has
-- begun is a pending authorization.
--
--   external_id  the unsigned 64-bit id stored as the signed number with the same bits (SQLite's
--                INTEGER is signed 64-bit), one to one
--   login        1 to 100 characters, none a control character: the C0 range, DELETE and the C1
--                range, as `ExternalLogin` (SQLite's length() counts characters of a TEXT value)
--   linked_at,
--   updated_at   microseconds since the Unix epoch, like every time of this store
--
-- The two keys are the port's rules: PRIMARY KEY (owner, provider) is one link per person and
-- provider; UNIQUE (provider, external_id) is one account, one person. One writer and one BEGIN
-- IMMEDIATE transaction make a put one decision; the unique index is the guard that does not depend
-- on that.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE account_links (
    owner       TEXT    NOT NULL CHECK (owner <> ''),
    provider    TEXT    NOT NULL CHECK (provider IN ('github')),
    external_id INTEGER NOT NULL,
    login       TEXT    NOT NULL CHECK (length(login) BETWEEN 1 AND 100
                                        AND login NOT GLOB '*[' || char(1) || '-' || char(31)
                                                           || char(127) || '-' || char(159) || ']*'),
    state       TEXT    NOT NULL CHECK (state IN ('linked', 'needs_relink')),
    linked_at   INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    CONSTRAINT account_links_pk PRIMARY KEY (owner, provider),
    CONSTRAINT account_links_account_key UNIQUE (provider, external_id)
) WITHOUT ROWID;
