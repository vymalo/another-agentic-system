-- People's own skills, kept apart from their cloud agents (ADR 0140). A cloud agent gets a copy in its own row, so
-- nothing here refers to `cloud_agents` and deleting a skill changes no agent.
--
-- person_skills, one row per skill:
--   id            `s-` and 12 of a-z and 0-9
--   owner         the person (`UserId`); named `owner`, so `orch_owner_move()` (migration 0042) moves it
--   title         the person's name for it
--   name          the name a cloud agent knows it by; never changed after the insert
--   description   when to use it
--   text          the Markdown body, without frontmatter
--   files         {path: text}
--   source        {kind: written|file|github, repository, path, commit}: what the app said; nothing is fetched
--   bytes         the size a form counts: description, text and files together
--   revision      from one sequence, drawn by the statement that writes the row
--   updated_at    when it was changed last
--
-- The room of a library (how many skills, how many bytes) is kept by the adapter under a lock of the owner.
--
-- Never edit an applied migration; add a new one.

CREATE SEQUENCE person_skill_revisions AS bigint MINVALUE 1;

CREATE TABLE person_skills (
    id          text        NOT NULL CHECK (id ~ '^s-[a-z0-9]{12}$'),
    owner       text        NOT NULL CHECK (owner <> '' AND char_length(owner) <= 254),
    title       text        NOT NULL CHECK (title <> '' AND char_length(title) <= 80),
    name        text        NOT NULL CHECK (name <> '' AND char_length(name) <= 64),
    description text        NOT NULL CHECK (description <> '' AND char_length(description) <= 1024),
    text        text        NOT NULL,
    files       jsonb       NOT NULL CHECK (jsonb_typeof(files) = 'object'),
    source      jsonb       NOT NULL CHECK (jsonb_typeof(source) = 'object'),
    bytes       bigint      NOT NULL CHECK (bytes >= 0),
    revision    bigint      NOT NULL CHECK (revision > 0),
    updated_at  timestamptz NOT NULL,
    CONSTRAINT person_skills_pk PRIMARY KEY (id),
    CONSTRAINT person_skills_name_per_owner UNIQUE (owner, name)
);
