# Signed turns: mock-agent checks and what was checked

Part of [signed turns (v1)](../signed-turns-v1.md).

**Mock-agent checks**, each red before its fix:

- Each of these is refused with its reason:
  - a wrong `typ`, `alg: none`, an unknown or revoked `kid`;
  - a changed `cnv`, or a row for another task's run (`wrong_run`);
  - a reordered pair, a gap in `idx`, a missing statement, a dropped tail.
- A steered task, with a person's row between two of the agent's, still verifies.
- The log never holds a row's content or a signature. A refused row is absent from the export.
- A card whose `params` are malformed reads as unlisted.

[What was checked in adam-rs](checked-in-adam.md).
