# Routing an approved hand-off

A decision **sends the hand-off on** when it is `approve`, `edit`, `redirect`, or the system's `auto`. It writes one `turn_started` per receiving member, in the same commit as its `handoff_decided`. A `stop`, an `expired`, a redirect over the cap and a decision with nothing waiting write none: the floor is the person's.

- **The note.** The member is told the person's edit, else the member's own note. A redirect keeps the member's note.
- **The fan-in.** When the last member of a fan-out ends, its commit also writes `fan_in` for the member that fanned out. That member is told each result, labelled and cut at 16 KiB, with any hand-off asked for. It is data from teammates, never an order.
- **The thread.** A thread the hand-off blocked works again. One blocked for another reason (a held check, a waiting tool call) stays blocked.
- **The log decides, once.** The write holds only if no one committed since the log was read. A message of the person that came first is never routed over. A proposal routes at most once, whatever the order of answers, timers and messages.
- **No tier, no grant.** A routed turn holds a member, a number and a note. The member runs at the thread's tier with its own agent's scopes, and is told only what this thread's log wrote for it.

`App::routed_team_turns` reads the log and answers the routed turns that have not ended, each with the text its member is told. The dispatcher starts them. That wiring, and the call of `end_team_turn` when a member's turn ends, are **not built yet**.
