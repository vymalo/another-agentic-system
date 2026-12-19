# Schedules (v1): the web screen

Part of [A person's schedules (v1)](../schedules-v1.md).

**My schedules** (account menu) lists a person's schedules, narrowed to one agent. It adds one from an agent, a prompt, and a cron with a zone or one instant, and deletes one after a confirmation. Each refusal appears beside its field, chosen by `code` and `at`. A schedule with a thread links to it. A fired `at` schedule says "Done, it fired once". A stopped one says "Never: it is stopped".

A note under a schedule says what differs from the timetable, with a word and an icon, never a colour alone. **Stopped** gives the `stoppedReason` in words and says it never sends again. **Held** (`blocked`, `roles_stale`) says what the person can do. **Skipped** (`allowance`, `agent_unavailable`, `other`) says the last time was lost. A refusal older than the last firing is not shown.

The thread marks a scheduled message with a **Scheduled** badge, read from `metadata["vymalo.origin"] = "schedule"` on its `TEXT_MESSAGE_START`. The AG-UI projection writes it for a schedule's message, and `mcp` for an MCP client's.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../web/e2e/__screens__/desktop-dark-schedules-page.png">
  <img src="../../../web/e2e/__screens__/desktop-light-schedules-page.png" alt="The My schedules page: three schedules (a weekly one for Adam, a monthly one for Reviewer and a one-time one that is done), each with its timetable, next and last time, and a Delete button." width="720">
</picture>

*The list, from the web's mock server.*

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../web/e2e/__screens__/desktop-dark-schedules-refused.png">
  <img src="../../../web/e2e/__screens__/desktop-light-schedules-refused.png" alt="The add form after a refusal: the cron expression field is marked and the words under it say it is not a cron expression." width="720">
</picture>

*A refusal under its field.*

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../web/e2e/__screens__/desktop-dark-schedules-stopped-and-held.png">
  <img src="../../../web/e2e/__screens__/desktop-light-schedules-stopped-and-held.png" alt="The My schedules page with three notes: a schedule Held because the account is paused, one Held because the app has not seen the person signed in for a while, and one Stopped because its API key was revoked, each with what the person can do." width="720">
</picture>

*Two held schedules and a stopped one with its reason.*
