# Save the preset

Part of [Run a team chat locally](../run-a-team-chat-locally.md). A preset is a saved team. Save this as `preset.json` (every field: [Teams](../../api/teams-v1.md); `handoffApproval: "ask"` makes each hand-off wait for you):

```json
{
  "name": "release-notes",
  "title": "Release notes",
  "lead": "planner",
  "members": [
    {"name": "planner", "target": {"agentId": "mock-team-planner"}, "role": "Plans the work and hands it to the writer."},
    {"name": "writer", "target": {"agentId": "mock-team-writer"}, "role": "Writes the draft and hands it to the reviewer."},
    {"name": "reviewer", "target": {"agentId": "mock-team-reviewer"}, "role": "Checks the draft and asks the person to confirm."}
  ],
  "charter": "Write short release notes. Work in this order: the planner, the writer, the reviewer.",
  "maxHandoffs": 6,
  "handoffApproval": "ask",
  "pushTokens": 4000
}
```

In the web, sign in as `team@example.com` and open **My teams** in the account menu; the form has the same fields. Or use the API with `dev/lib/rpc.sh`:

```sh [terminal]
base=http://127.0.0.1:8080
id_header=$(sh dev/auth-header.sh team@example.com)
. dev/lib/rpc.sh
rpc createTeam body:=@preset.json
```

The answer holds the preset's `id`; keep it.
