-- Who the operator's hook allowed a first run on an agent that needs a proof (issue #295, `signup.mode:
-- verify` of the configuration). A table of its own, beside `signup_admissions` (0062): an admission there is
-- given by an invitation, and here there is none.
--
--   owner      the person (`UserId`), as `threads.owner` is; named `owner`, so `orch_owner_move()`
--              (migration 0042) moves it with the other tables of people
--   proven_at  when the hook first said `allow`
--
-- One row per person, or two after `orch_owner_move()` gave two addresses of one person one key: the key holds
-- `proven_at` so that the move does not fail. A refusal is not kept: the hook is asked again at the person's next attempt. The hook's
-- own answer, its reason and what it was told are not kept either.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE signup_proofs (
    owner     text        NOT NULL CHECK (owner <> ''),
    proven_at timestamptz NOT NULL,
    CONSTRAINT signup_proofs_pk PRIMARY KEY (owner, proven_at)
);
