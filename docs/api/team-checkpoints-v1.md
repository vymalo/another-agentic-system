# Checkpoints of a team (v1)

- **Status:** contract for [ADR 0074](../architecture/09-architecture-decisions.md), slice T4. *Verified*: the in-memory tests of the orchestrator crates. *Unverified*: a dispatcher that starts the turns (not wired yet), and Postgres in a deployed stack.
- **Covers:** how a checkpoint is asked for, what it wins over, and how the person answers it.

A checkpoint stops the team and gives the floor to the person. **It never raises the access tier**: no event, tool argument or answer has a field for one.

**A checkpoint wins over a hand-off.** A turn that asks for both writes the checkpoint and **no** `handoff_proposed`: nothing routes past the pause, `auto` and `after` included. A failed or stopped turn never pauses. **A member inside a fan-out never pauses the team.**

## More

- [Asking for a checkpoint](team-checkpoints-v1/asking.md)
- [The checkpoint tool](team-checkpoints-v1/tool.md)
- [Answering a checkpoint](team-checkpoints-v1/answering.md)
