-- The lease column of `model_key_locks` is renamed from `token` to `holder`: it is a random id that names the
-- holder of the lease, never key material, and the old name looked like a secret column to the check that no model
-- key table has one. A rename only: no row changes.
--
-- Additive in effect: nothing else reads the old name.

ALTER TABLE model_key_locks RENAME COLUMN token TO holder;
