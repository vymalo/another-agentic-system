# Continue the checkpoint

Part of [Run a team chat locally](../run-a-team-chat-locally.md), after [the hand-offs](chat.md).

The reviewer ends with `[checkpoint: ...]`, so the chat pauses on a **checkpoint card** with Continue. A checkpoint wins over a hand-off: a member that asks for both pauses the team and hands nothing on.

```sh [terminal]
cargo xtask dev rpc decideCheckpoint threadId="$THREAD" checkpoint:=1 body:='{"decision":"continue"}'
```

The chat is `idle` and the floor is yours. The job is over, the work is not finished, and Continue starts no turn ([settling the thread](../../api/team-dispatch-v1/settling.md)).
