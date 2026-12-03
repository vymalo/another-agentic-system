-- The thread of a run's binding (ADR 0084, amended 2026-12-03): the injector is lent a lease, and
-- the gateway answered a payer, only with a thread token of this thread minted for the bound agent.
-- A binding written before this column has no thread and is never lent again (fail closed): it is
-- short-lived (24 hours at most) and the next bind of a live run writes its thread. Tombstones keep
-- answering the meter, which needs no thread.
ALTER TABLE run_leases ADD COLUMN IF NOT EXISTS thread text;
