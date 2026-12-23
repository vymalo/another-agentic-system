# The team, and the script

Part of [Run a team chat locally](../run-a-team-chat-locally.md). Three agents, `mock-team-planner`, `mock-team-writer` and `mock-team-reviewer`, are listed in `dev/agents.yaml`: three names for one WireMock service, `mock-team` (`dev/wiremock/team/`). It answers as the member the orchestrator names:

| Member | Answers | Last line |
|---|---|---|
| `planner` (lead) | a plan | `@writer Write the release notes for version 2 from this plan.` |
| `writer` | a draft | `@reviewer Check the draft for tone and accuracy.` |
| `reviewer` | a review | `[checkpoint: The notes are ready to publish. Please confirm.]` |

The mock does not hand off or pause; it only writes those lines and the orchestrator does the rest. A last line `@name` is [a hand-off](../../api/team-handoffs-v1.md#writing-a-hand-off); `[checkpoint: ...]` is [a checkpoint](../../api/team-checkpoints-v1/asking.md).

## Run the script

```sh [terminal]
cargo xtask dev e2e team
```

It prints `ok` or `FAIL` per check. With the other scenarios: `cargo xtask dev e2e-all team`.
