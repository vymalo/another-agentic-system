# Read the log, and see who spoke

Part of [Run a team chat locally](../run-a-team-chat-locally.md). The log is the truth of a team chat:

```sh [terminal]
cargo xtask dev export-thread "$THREAD" - | jq -c '.events[] | select(.kind | test("team|turn|handoff|fan_in")) | {seq, kind, data}'
```

| Event | Says |
|---|---|
| `team_formed` | a copy of the preset (lead, members, cap); deleting the preset later changes nothing |
| `turn_started`, `turn_finished` | which member ran: planner, writer, reviewer |
| `handoff_proposed` | `from`, `to`, a `proposal` number, the `note` |
| `handoff_decided` | your answer, or the timer's (`auto`, `expired`) |
| `team_checkpoint` | the member's `reason`; then your `decision` |

## Who spoke

The `vymalo.team` card lists members and lead ([team frame](../../api/team-frame-v1.md)). A member's turn is a sub-agent in the AG-UI stream, with `metadata["vymalo.member"]`:

```sh [terminal]
cargo xtask dev rpc --events connectThread threadId="$THREAD" mode=run | jq -c 'select(.type == "SUBAGENT_STARTED" or .type == "TEXT_MESSAGE_START") | {type, member: .metadata["vymalo.member"]}'
```

`cargo xtask dev e2e team` asserts the three turns and words carry `planner`, `writer`, `reviewer`, in order.
