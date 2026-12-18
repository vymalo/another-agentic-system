-- One long chat for each Kombi (the app's ADR 0025): a person's main thread with an agent.
--
--   threads.main   true for the owner's main thread with the thread's agent. Fixed when the thread is
--                  created and never changed. A fork, an edit and a helper of it are not main.
--
-- The partial unique index is the rule: one main thread for each owner and agent. A second open for the
-- pair finds the first (`open_main_thread`), and a racing twin loses on this index and answers the winner.
-- The same index serves the lookup of the main thread.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN main boolean NOT NULL DEFAULT false;

CREATE UNIQUE INDEX threads_main ON threads (owner, agent_id) WHERE main;
