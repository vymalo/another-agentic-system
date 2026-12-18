# A2A extension: child sessions (v1): Verified and unverified (2026-11-18), part 7

Part 7 of [A2A extension: child sessions (v1): Verified and unverified (2026-11-18)](verified-and-unverified-2026-11-18.md).

- *Verified 2026-11-28* by reading adam-rs at `05bc4475` (adam-rs #464, `crates/adam-a2a-runtime/src/child_sessions.rs`: `parse_config`, `config_value`, `CONFIG_OPTIONS`, `REMOTE_REFUSED`; `crates/adam-runtime/src/session.rs`: `SessionConfig`, `SessionBounds::admit`; `crates/adam-a2a-runtime/src/session_events.rs`): `start.config` is the seven camelCase members above. `null` and an empty object are "none", an unknown member is refused with the list of options, a non-number with "a whole number". A remote helper refuses every option but `timeLimit` and `maxRounds`, a helper whose bounds are not known refuses any `config`. The admitted object is reported as `config` (camelCase, only the members set, absent when none). On the session's row and on each event and on a round's own object (`round_object`). `timeLimit` is **minutes** (`session.rs`, `time_limit: Option<u32>`), not a duration string; a double such as `20.0` is refused (`parse_config` reads `Value::Number` as `u64`).

Next: [part 8](verified-and-unverified-2026-11-18-8.md).
