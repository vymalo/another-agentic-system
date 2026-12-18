# AG-UI binding: The agent's checks artifact (1 of 14)

[All parts](../the-agent-s-checks-artifact.md)

## Verification (the gate) (continued)

### The agent's `checks` artifact

The contract the gate reads (`orch_core::recognise_artifact`, ADR 0018). An artifact named `checks` whose data part is a
JSON object:

| Field | |
|---|---|
| `passed` | boolean, required |
| `commit` | the full 40-hex commit the checks ran on, required; they count only when it is the pushed commit (a `branch` artifact) |
| `summary` | one line, optional |
| `findings` | the failing checks, optional. Each is a string, or an object (the coder writes `{check, message}`) |
| `base_commit` | optional full commit hash: the base the failing checks were re-run on, for the note |
| `preexisting` | optional boolean: `true` marks **every** finding of the report as pre-existing (the coder's shape: one command, re-run on the base, fails there too) |

A finding object may carry **`preexisting: true`** (a boolean, exactly) and `base_commit`: the check was re-run on the base
commit of the pushed work (the commit the branch was cut from) and fails there too, so this work did not cause it
([ADR 0018, 2026-10-07](../../../architecture/09-architecture-decisions.md)).
What the gate does with it:
