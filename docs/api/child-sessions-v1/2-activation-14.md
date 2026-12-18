# A2A extension: child sessions (v1): 2. Activation, part 14

Part 14 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

- `config` is a **patch**: a member set to `null` returns that option to the folder's own, a member left out is unchanged, and
  the patch names at least one member. Its options are the members of `start.config` ([section 4](2-activation-7.md#4-a-person-starts-a-session));
  an option the helper does not take, or one this page does not name, is refused.
- It is admitted against the helper's bounds **at the time of the edit** and may set an option back up to them, never past them
  (adam-rs ADR 0054 decision 11). An unknown member, a value that is not an integer, a value outside its bounds, a `config`
  that is not an object, an `edit` with another member, or a patch that names no member is `InvalidParams`, and nothing is
  written.
- A **working** session takes the edit at its round's next step: the options that take effect at the next model call apply from
  there, the others from the next round. An **idle** session's edit is a round that calls no model and counts toward the
  session's most rounds; it has no report (a read gives the last round that worked). A **closed** session is
  `UnsupportedOperationError`.

Next: [part 15](2-activation-15.md).
