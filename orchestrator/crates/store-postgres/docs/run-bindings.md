# `RunBindingStore` (ADR 0108), breaking

`PgRunBindings` has `end(run, ended_at, sweep_before)` instead of `delete`, and `person_of(run, ended_after)`; `get` returns live bindings only. An ended run rebinds only to the same agent and person (the model may change); another bind drops the tombstone and is a `Conflict`.
