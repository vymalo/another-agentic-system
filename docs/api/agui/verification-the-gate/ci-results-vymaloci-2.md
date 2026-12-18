# AG-UI binding: Verification (the gate) (7 of 12)

[All parts](../verification-the-gate.md)

- **The id is `ci-<provider>-<sha>-<name>-<seq>`, unique per report**: the provider (`generic` or `github`), the full
  40-digit commit hash, the check's name and the report's `seq` in the thread's log (the inbox stores a delivery once, so
  each report is one event). It depends on the log alone, so the same log projects to the same ids for every viewer and
  every replay. **A report never replaces another card**: the snapshot says `replace: false`, so a later report about
  the same commit and check, a rerun, a repeat or a forged one leaves the earlier card, red evidence included. (An
  earlier version keyed the id by commit and name and replaced; a second report could hide a red one.) The verdict of the
  gate is not this card but the `vymalo.check` card of source `ci`, which is replaced in place as the gate decides. The
  card is the orchestrator's (no `subagentRunId`) and carries the actor `system`.
