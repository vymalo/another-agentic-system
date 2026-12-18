# A2A extension: child sessions (v1): Verified and unverified (2026-11-18), part 6

Part 6 of [A2A extension: child sessions (v1): Verified and unverified (2026-11-18)](verified-and-unverified-2026-11-18.md).

- *Read 2026-11-28 (ANR-224)* by reading adam-rs at `2a6300b`: the A2A front takes `start.config` and `edit` (adam-rs #464 and
  #546; `parse_config`, `parse_edit`, `CONFIG_OPTIONS` — the ten members of section 4, `tokenBudget`, `tools` and `denyTools`
  included), the runtime holds `SessionHeader.deleted` and `edits`, and **the front does not yet take `close.delete` nor list
  `agents[].config` on the card** (ADR 0054 slice 10, which depends on this amendment). So the two members are decided and
  written here, and no agent is verified to serve them: a client sends `delete` only to an agent known to honour it, as
  [section 6](6-closing-a-session.md#6-closing-a-session) says. The orchestrator's card reader takes `agents[].config` from this change on; a malformed
  one is no config, and nothing shows it to the person yet.

Next: [part 7](verified-and-unverified-2026-11-18-7.md).
