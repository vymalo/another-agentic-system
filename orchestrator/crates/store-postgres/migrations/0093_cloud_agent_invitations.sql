-- The invitations to a person's cloud agent, and the members they make (ADR 0131, amendment 13): one row
-- per invitation, beside the log. The creator makes it; one person accepts it and is then a member of the
-- agent. Revoking deletes the row, so no state of a row could read as a grant after it.
--
--   id           the invitation's id (not secret): what the creator revokes it by
--   agent        the agent it is to. The row goes with the agent
--   label        the creator's own note of whom it is for. It may name a person, so it is never logged
--   digest       64 lowercase hexadecimal characters, the SHA-256 of the code. The code itself is never kept
--   owner        the member: the person (`UserId`) who accepted it, NULL while nobody has. It is named
--                `owner` because the membership is that person's, so `orch_owner_move()` (migration 0042)
--                moves it with the other tables of people. The creator is `cloud_agents.owner`
--   created_at, expires_at   when it was made, and when it can no longer be accepted
--   accepted_at  when it was accepted: set with `owner`, never without. A membership does not expire
--
-- Never edit an applied migration; add a new one.

CREATE TABLE cloud_agent_invitations (
    id          uuid        NOT NULL,
    agent       text        NOT NULL,
    label       text        NOT NULL CHECK (char_length(label) <= 80),
    digest      text        NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    owner       text        CHECK (owner <> ''),
    created_at  timestamptz NOT NULL,
    expires_at  timestamptz NOT NULL CHECK (expires_at > created_at),
    accepted_at timestamptz,
    CONSTRAINT cloud_agent_invitations_pk PRIMARY KEY (id),
    CONSTRAINT cloud_agent_invitations_digest_key UNIQUE (digest),
    CONSTRAINT cloud_agent_invitations_accepted_both CHECK ((owner IS NULL) = (accepted_at IS NULL)),
    CONSTRAINT cloud_agent_invitations_agent_fk FOREIGN KEY (agent)
        REFERENCES cloud_agents (id) ON DELETE CASCADE
);

CREATE INDEX cloud_agent_invitations_agent_idx ON cloud_agent_invitations (agent, created_at, id);
CREATE INDEX cloud_agent_invitations_owner_idx ON cloud_agent_invitations (owner) WHERE owner IS NOT NULL;
