# Usage: checked against

Part of [usage (v1)](../usage-v1.md).

**adam-rs at `677692c1`** (2026-12-05, `urgency`): `crates/adam-a2a-runtime/src/usage.rs` (`urgency_report` and its three tests), `crates/adam-model/src/urgency.rs` (`as_str` of `Urgency`, `Mechanism`, `Downgrade`) and `docs/reference/extensions.md`. The member and its words are those of section 3. An interactive call has no member, and the card does not change. A test, `a_report_with_an_urgency_member_is_read_and_the_member_is_ignored` (`orchestrator/crates/a2a-mapping`), shows a report with the member reads as the same report without it. Not checked: a real agent run that serves a deferred or bulk call end to end (no mock sends the member).

**adam-rs at `55bbe9f`** (2026-10-27, `sandbox`): `docs/decisions/0043-sandbox-time-as-usage.md` and `crates/adam-a2a-runtime/src/usage.rs` (`totals_metadata`). The agent writes `sandbox` beside `totals` in the four shapes of section 5, with `totals` always there, entries at most 8 and integer counts. The card does not change.

Continues in [part 2](checked-against-2.md).
