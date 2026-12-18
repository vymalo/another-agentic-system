# AG-UI binding: Verification (the gate) (6 of 12)

[All parts](../verification-the-gate.md)

### CI results (`vymalo.ci`)

When a CI system reports on a commit ([`webhooks.md`](../../webhooks.md)), the orchestrator logs a `ci_result` event and the
projection shows it as a `vymalo.ci` card, **for every report**: a report the gate counts (the pushed commit, a required
name) and one it does not (another commit, a check nobody asked for, a repeat) are both cards. What the gate made of a report is the `vymalo.check` card of the source `ci` next to it.
