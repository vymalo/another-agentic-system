# The lead that reads its thread

Part of [Run a team chat locally](../run-a-team-chat-locally.md). A WireMock member calls no tool. To see `read_thread`, the lead is `team-lead`, a folder agent (`dev/agents/team-lead/agent`) on a scripted model (`mock-team-lead`, `dev/wiremock/model/mappings/team-lead.json`), so it calls the same tools every run:

```sh [terminal]
cargo xtask dev e2e team-lead
```

It saves the preset `lead-reads` (lead `lead` on `team-lead`, member `helper`) and sends two messages:

1. `[mock:team-read]`: the lead calls `read_thread` 30 times with `include: "steps"`, one a turn (two `agent_step` events each, so over 60 events). It says how many times, and the thread ends `done`. Every second call also passes `cursor: "0.0"`, the first page again. The agent refuses a third identical call with an identical result, and a new step may not be in the log yet.
2. `[mock:team-summary]`: the lead calls `read_thread` with `include: "summary"`. With 50 or more events the orchestrator asks its `description` model ("Mock thread description."). It writes a `team_summary` event from event 1 to the last multiple of 50, and the lead repeats it ([the summary](../../api/team-reading-v1/summary.md)).

The script reads the model's journal to check each result went back to the lead. By hand:

```sh [terminal]
cargo xtask dev export-thread "$THREAD" - | jq -c '.events[] | select(.kind == "team_summary") | {seq, data}'
```

**Not shown:** the members' own tokens, since only the lead's agent may call the team tools and `helper` gets no turn. Also not shown: a summary the model wrote, as the script's text never changes.

## Clean up

```sh [terminal]
cargo xtask dev rpc deleteTeam teamId="$TEAM_ID"
```
