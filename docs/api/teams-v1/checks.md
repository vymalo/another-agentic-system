# The checks of a preset and its revisions

## The order of the checks

401, 403 `no_access`, 415 (the body is `application/json`), the shape (400 `bad_request`, in fixed words that quote nothing), then for a replace 404 and 409 `stale_revision`, then the values (400 with `code` and `at`), the agents (422), and last the store (409 `name_taken`, then `too_many_teams`). A bad id or cursor is 400 (`bad_request`, `bad_cursor`).

## The rules a save is refused by

400 with `code` and `at` (a field, or `members.<i>[.<field>]`): `bad_name`, `bad_title`, `bad_charter`, `bad_members` (the count, or a name twice), `bad_member_name`, `bad_member_role`, `bad_member_agent`, `bad_member_release`, `bad_lead`, `bad_max_handoffs`, `bad_handoff_approval`, `bad_checkpoint`, `bad_push_tokens`. They are `orch_core::TeamPreset::new` (`orchestrator/crates/core/src/team/presets.rs`). A problem never holds a word of the preset.

## Revisions

A `revision` is a number of one sequence, **never given twice**, a delete included. A write naming a revision the preset is no longer at is **409 `stale_revision`**: read again. A deleted preset stays deleted. Creating is `POST` only.
