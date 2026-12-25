-- Shared projects (ADR 0139): the project, its people and its invitations. The rules are the core's
-- (`orch_core::Project`); these tables keep what came out of them, and refuse what no rule makes.
--
-- projects
--   offered_to   the person (`project_people.id`) the owner offered it to
--
-- project_people: one row per person who is or was in the project. It stays when they leave, because their
-- words stay
--   id           what names the person in this project alone; no answer names them otherwise
--   owner        who they are (`UserId`), NULL once their account is erased. It is named `owner` because the
--                membership is that person's, so `orch_owner_move()` (migration 0042) moves it. It does NOT mean
--                the owner of the project: that is `role = 'owner'`
--   left_at      when they left, NULL while they are in it
--   pledge       the last pledge they signed for this project (`orch_core::KeptPledge`). It counts only while they
--                own the project
--
-- project_invitations: one row per invitation, until it is revoked or ends
--   label        the maker's own note. It may name a person, so it is never logged
--   digest       the SHA-256 of the code. The code itself is never kept
--   accepted     whether somebody used it. It does not say who
--
-- Never edit an applied migration; add a new one.

CREATE TABLE projects (
    id          uuid        NOT NULL,
    name        text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    about       text        NOT NULL CHECK (char_length(about) <= 500),
    chat_memory boolean     NOT NULL,
    offered_to  uuid,
    created_at  timestamptz NOT NULL,
    updated_at  timestamptz NOT NULL,
    CONSTRAINT projects_pk PRIMARY KEY (id)
);

CREATE TABLE project_people (
    project     uuid        NOT NULL,
    id          uuid        NOT NULL,
    owner       text        CHECK (owner <> ''),
    name        text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
    role        text        NOT NULL CHECK (role IN ('owner', 'manager', 'member')),
    joined_at   timestamptz NOT NULL,
    left_at     timestamptz,
    pledge      jsonb,
    CONSTRAINT project_people_pk PRIMARY KEY (project, id),
    CONSTRAINT project_people_project_fk FOREIGN KEY (project) REFERENCES projects (id) ON DELETE CASCADE,
    CONSTRAINT project_people_known_while_in CHECK (owner IS NOT NULL OR left_at IS NOT NULL)
);

-- One row per person of a project, and one owner while they are in it.
CREATE UNIQUE INDEX project_people_person_idx ON project_people (project, owner) WHERE owner IS NOT NULL;
CREATE UNIQUE INDEX project_people_one_owner_idx ON project_people (project) WHERE role = 'owner' AND left_at IS NULL;
CREATE INDEX project_people_owner_idx ON project_people (owner) WHERE owner IS NOT NULL;

CREATE TABLE project_invitations (
    project     uuid        NOT NULL,
    id          uuid        NOT NULL,
    label       text        NOT NULL CHECK (char_length(label) <= 80),
    role        text        NOT NULL CHECK (role IN ('manager', 'member')),
    digest      text        NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    created_at  timestamptz NOT NULL,
    expires_at  timestamptz NOT NULL CHECK (expires_at > created_at),
    accepted    boolean     NOT NULL,
    CONSTRAINT project_invitations_pk PRIMARY KEY (project, id),
    CONSTRAINT project_invitations_digest_key UNIQUE (digest),
    CONSTRAINT project_invitations_project_fk FOREIGN KEY (project) REFERENCES projects (id) ON DELETE CASCADE
);
