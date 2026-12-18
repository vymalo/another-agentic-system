# A2A extension: access tier (v1): 5. The agent's duties, part 9

Part 9 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

A **mention** is the one place where one agent's work reaches another that the person did not open a thread with, so it must not be a
way round the person's role. When a message mentions an agent, the orchestrator pins on the mention the cap of the person's roles on
**that** agent (`mentions[].tierCap`, written by the application, never read from a client; none when no role of theirs caps it). The
`ask_agent` row carries it, and the dispatcher sends the ask under the highest tier the asked agent's live card offers within the
lower of its `default` and the cap. This is not the parent's tier passed down: a thread at `bypass` whose person is capped at `plan`
on the mentioned coder asks it at `plan`, and a thread at `plan` whose person has no cap on the coder asks it at none. An asked agent
that offers no tier within the cap, or lists the extension badly, is **not asked**: the ask fails (no task is started) and
`ask_finished` says why. A card that lists no tier is asked as it always was, and the cap waits for the day it does.

Next: [part 10](5-the-agent-s-duties-10.md).
