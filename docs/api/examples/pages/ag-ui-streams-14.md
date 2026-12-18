# Golden event transcripts: AG-UI streams, part 14

Part 14 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `ci.agui.json` golden is the CI gate a viewer reads (ADR 0017, [`../agui.md`](../../agui/verification-the-gate.md#ci-results-vymaloci)): **one
run** across two attempts, the `vymalo.check` card of the source `ci` (`check-1-1-ci`, pending, then failed), between them
the `vymalo.ci` card of the report (`ci-<sha>-ci/build`, `replace: true`: conclusion, `passed`, `shortSha`, url and
summary), `vymalo.rework`, the next attempt's subagent, and the same again for a green report on the second commit.
Its event log is produced with the fake agent's `verify-ci` script and two reports the test sends through the inbox.

The `a2ui.agui.json` golden is the A2UI story a viewer reads: the surface as **two snapshots of one
activity** (`a2ui-3`, `replace: true`, the second carrying both payloads), the question, then the run of the
user's action (`vymalo.action`, no text message) and the answer. It goes through the reference client
like the others; the client's `expected/a2ui.json` shows the surface holding the operations of both.

Next: [Run responses](ag-ui-streams-15.md).
