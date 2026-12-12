-- Who linked which external account (ADR 0064, decision 4; slice 3a of #279): the non-secret facts of
-- a person's link to an account at a provider. One table of its own, beside the log: no event records a
-- link, a fork does not inherit it, an export does not carry it and a shared thread does not show it,
-- and deleting a thread erases nothing of it (ADR 0064, decision 14).
--
-- A link holds NO SECRET. The tokens are sealed in the secret store under a `link:` key (ADR 0046) and
-- the authorization that has begun is a pending authorization (migration 0051): neither is here, and no
-- column can hold a token.
--
--   owner        the person (`UserId`), as `threads.owner` is. NOT EMPTY, no length cap and no check of
--                case, for the reasons of `user_tool_servers.owner` (migration 0021). The column is
--                named `owner`, so `orch_owner_move()` (migration 0042) moves it to the identity
--                provider's `sub` with the other tables of people
--   provider     the closed set of `LinkProvider` (`github`). A new provider widens the check in a new
--                migration
--   external_id  the provider's own id of the account (`ExternalId`, an unsigned 64-bit number),
--                stored as the signed 64-bit number with the same bits: the mapping is one to one,
--                so uniqueness and equality are the port's. The id is the key of the link; a login
--                can be renamed
--   login        for display only, 1 to 100 characters and no control character (`ExternalLogin`)
--   state        linked | needs_relink (`LinkState`). Unlinked is no row
--   linked_at    when the person linked this account, as the caller says (`now` of the call)
--   updated_at   when the row last changed
--
-- The two keys are the port's rules:
--
--   PRIMARY KEY (owner, provider)       one person, one link per provider
--   UNIQUE (provider, external_id)      one account, one person: of any number of people who link one
--                                       account at the same time the index lets one through, and the
--                                       others fail with a unique violation of this constraint, which
--                                       the adapter reads as `AccountTaken`
--
-- There is no foreign key: a person is not a row of this database (the identity provider's account,
-- ADR 0043 and the erasure of a person, #294). Erasing a person removes their rows by `owner`.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE account_links (
    owner       text        NOT NULL CHECK (owner <> ''),
    provider    text        NOT NULL CHECK (provider IN ('github')),
    external_id bigint      NOT NULL,
    login       text        NOT NULL CHECK (char_length(login) BETWEEN 1 AND 100
                                            AND login !~ '[\u0001-\u001f\u007f-\u009f]'),
    state       text        NOT NULL CHECK (state IN ('linked', 'needs_relink')),
    linked_at   timestamptz NOT NULL,
    updated_at  timestamptz NOT NULL,
    CONSTRAINT account_links_pk PRIMARY KEY (owner, provider),
    CONSTRAINT account_links_account_key UNIQUE (provider, external_id)
);
