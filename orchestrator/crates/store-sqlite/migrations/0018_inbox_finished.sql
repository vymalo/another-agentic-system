-- The inbox sweep (ADR 0094, slice R2): the finished rows older than the retention are found by a
-- range scan of this index, so the claim indexes stay as they are. The Postgres form is `0055`.

CREATE INDEX inbox_finished ON inbox (updated_at) WHERE status IN ('applied', 'expired', 'dead');
