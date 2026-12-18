# AG-UI binding: The agent's checks artifact (3 of 14)

[All parts](../the-agent-s-checks-artifact.md)

*Unverified (2026-10-07):* that adam-rs's coder writes `preexisting` and `base_commit` this way; the contract above is this
repository's side, written against the description of the change to the coder's `checks` artifact that is in progress.
*Verified 2026-10-08* (adam-rs `bin/adam-coder/src/tools/checks.rs` at `8e1133d`, `ChecksReport`): the coder marks the **report**,
not a finding: `preexisting: true` and `base_commit` beside `passed: false`, its findings strings. The gate reads that mark too
since 2026-10-08 ([ADR 0018](../../../architecture/09-architecture-decisions.md)); a report
marked with anything but the boolean `true` is not marked.

### The verifier as a subagent

*Built 2026-09-30 (MVP slice 10).* When the gate requires the verifier, the orchestrator asks another configured agent
to review the commit the worker pushed. The consumer sees that agent as a subagent of its own, named after it, for exactly
as long as its verdict is awaited:
