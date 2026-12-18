-- One long chat for each Kombi: the SQLite form of `store-postgres/migrations/0084_main_thread.sql`,
-- which has the reasons for the column and the index. `main` is 0 or 1.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN main INTEGER NOT NULL DEFAULT 0 CHECK (main IN (0, 1));

CREATE UNIQUE INDEX threads_main ON threads (owner, agent_id) WHERE main = 1;
