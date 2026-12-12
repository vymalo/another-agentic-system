-- The inbox sweep (ADR 0094, slice R2): the finished rows older than the retention are found by a
-- range scan of this index, so the claim indexes above stay as they are. Never edit an applied
-- migration; add a new one.

CREATE INDEX inbox_finished ON inbox (updated_at) WHERE status IN ('applied', 'expired', 'dead');
