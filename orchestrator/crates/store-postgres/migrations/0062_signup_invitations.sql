-- The invitations of the sign-up gate and the people they admitted (issue #295, `signup` section of the
-- configuration). Two tables of their own, beside the log: no event records an invitation, a fork does not
-- inherit it, an export does not carry it.
--
-- A token is NEVER kept. The application makes 32 random bytes, shows them once in the answer of the call
-- that issued the invitation, and keeps only their SHA-256 digest. No column can hold a token.
--
-- signup_invitations, one row per invitation, kept after it is used or ended (the record of who invited whom):
--   id           the invitation's id (not secret): what an operator revokes it by, and the first part of the token
--   email        the address it is for, trimmed and lower-cased: the owner key the redeeming person must have
--   digest       64 lowercase hexadecimal characters, the SHA-256 of the token; unique
--   issued_by    the operator (`UserId`) who issued it
--   issued_at    when it was issued
--   expires_at   when it stops being good; after issued_at
--   redeemed_at  when it was redeemed; once set it is never changed
--   revoked_at, revoked_by      when and by whom it was revoked: both or neither
--
-- signup_admissions, one row per redeemed invitation: who it admitted.
--   invitation_id  the invitation; one admission per invitation
--   owner          the person (`UserId`), as `threads.owner` is; named `owner`, so `orch_owner_move()`
--                  (migration 0042) moves it with the other tables of people
--   admitted_at    when
--
-- A person is admitted while a row of signup_admissions names them and its invitation is not revoked.
-- Redeeming is one statement (a conditional UPDATE feeding the INSERT), so of many callers at once at most
-- one wins.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE signup_invitations (
    id          uuid        NOT NULL,
    email       text        NOT NULL CHECK (char_length(email) BETWEEN 3 AND 254
                                            AND email = lower(email)
                                            AND email ~ '^[^@[:space:][:cntrl:]]+@[^@[:space:][:cntrl:]]+$'),
    digest      text        NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    issued_by   text        NOT NULL CHECK (issued_by <> ''),
    issued_at   timestamptz NOT NULL,
    expires_at  timestamptz NOT NULL CHECK (expires_at > issued_at),
    redeemed_at timestamptz,
    revoked_at  timestamptz,
    revoked_by  text        CHECK (revoked_by <> ''),
    CONSTRAINT signup_invitations_pk PRIMARY KEY (id),
    CONSTRAINT signup_invitations_digest_key UNIQUE (digest),
    CONSTRAINT signup_invitations_revoked_both CHECK ((revoked_at IS NULL) = (revoked_by IS NULL))
);

CREATE INDEX signup_invitations_issued_idx ON signup_invitations (issued_at DESC, id DESC);
CREATE INDEX signup_invitations_email_idx ON signup_invitations (email);

CREATE TABLE signup_admissions (
    invitation_id uuid        NOT NULL,
    owner         text        NOT NULL CHECK (owner <> ''),
    admitted_at   timestamptz NOT NULL,
    CONSTRAINT signup_admissions_pk PRIMARY KEY (invitation_id),
    CONSTRAINT signup_admissions_invitation_fk FOREIGN KEY (invitation_id)
        REFERENCES signup_invitations (id) ON DELETE CASCADE
);

CREATE INDEX signup_admissions_owner_idx ON signup_admissions (owner);
