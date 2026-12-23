---
sidebarTitle: Run a team chat locally
---

# Run a team chat locally

Three agents work in one chat on your machine. You save a team, start a chat with it, answer two hand-offs and a checkpoint, and read the log. The agents are test doubles: nothing leaves your machine, and no model or key is needed.

`cargo xtask dev e2e team` runs the same steps and checks each. `cargo xtask dev e2e team-lead` shows a [lead that reads its thread](run-a-team-chat-locally/lead.md).

![You start a chat with the preset. The planner plans and hands off to the writer, and you approve. The writer drafts and hands off to the reviewer, and you approve. The reviewer asks for a checkpoint, and you continue.](run-a-team-chat-locally/flow.svg)

**Before you start:** the stack of [Run it locally](../getting-started.md) is up (`docker compose --profile app up -d --build --wait`). Rebuild once so the mock agent and the user `team@example.com` exist. `curl` and `jq` must be installed.

1. [The team, and the script](run-a-team-chat-locally/team.md)
2. [Save the preset](run-a-team-chat-locally/preset.md)
3. [Chat and hand-offs](run-a-team-chat-locally/chat.md), then [the checkpoint](run-a-team-chat-locally/checkpoint.md)
4. [Read the log, and see who spoke](run-a-team-chat-locally/log.md)
5. [The lead that reads its thread](run-a-team-chat-locally/lead.md), and clean-up
