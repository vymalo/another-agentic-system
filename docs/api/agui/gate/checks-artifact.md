# The agent's `checks` artifact

The contract the gate reads (`orch_core::recognise_artifact`, ADR 0018): an artifact named `checks` whose data part is a JSON object.

| Field | |
|---|---|
| `passed` | boolean, required |
| `commit` | the full 40-hex commit the checks ran on, required. They count only when it is the pushed commit (a `branch` artifact) |
| `summary` | one line, optional |
| `findings` | the failing checks, optional. Each is a string, or an object (the coder writes `{check, message}`) |
| `base_commit` | optional full commit hash: the base the failing checks were re-run on, for the note |
| `preexisting` | optional boolean: `true` marks **every** finding of the report as pre-existing (the coder's shape: one command, re-run on the base, fails there too) |

A finding object may carry **`preexisting: true`** (exactly a boolean) and `base_commit`: the check was re-run on the base commit of the pushed work (the commit the branch was cut from) and fails there too, so this work did not cause it (ADR 0018). [What the gate does with it](preexisting.md).

adam-rs's coder marks the **report**: `preexisting: true` and `base_commit` beside `passed: false`, its findings strings (`bin/adam-coder/src/tools/checks.rs`, `ChecksReport`). A report marked with anything but the boolean `true` is not marked.
