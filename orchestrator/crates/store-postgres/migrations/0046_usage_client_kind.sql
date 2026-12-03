-- The kind of client a task's usage belongs to (ADR 0065's ledger, ADR 0119's stamp): `phone`,
-- `desktop`, `web` or `agent`, as the edge in front of the orchestrator stamped it (`x-edge-kind`) on
-- the request of the message that started the task's job. The core writes it on the usage events
-- (`clientKind`, orch_core::ModelUsageData), and the store copies the latest event's into the row, so
-- a person's month can be split by client. NULL: the job's message did not come through the edge,
-- the edge named a kind outside the four, or the row was counted before the column existed. A label
-- of four values and no person: the device the edge stamps is never written here.
--
-- The CHECK is added NOT VALID and validated apart, so that adding it does not hold `usage_tasks`
-- under ACCESS EXCLUSIVE while every row is read (see `0023_usage_ledger.sql`): every existing row is
-- NULL, which the CHECK admits, and VALIDATE reads them under a lock that lets writes go on.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE usage_tasks ADD COLUMN client_kind text;
ALTER TABLE usage_tasks ADD CONSTRAINT usage_tasks_client_kind
    CHECK (client_kind IN ('phone', 'desktop', 'web', 'agent')) NOT VALID;
ALTER TABLE usage_tasks VALIDATE CONSTRAINT usage_tasks_client_kind;
