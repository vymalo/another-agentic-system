# The log and the bindings of a team thread

A team thread's log holds ten event kinds: `team_formed`, `team_member_added`, `team_member_removed`, `turn_started`, `turn_finished`, `handoff_proposed`, `handoff_decided`, `fan_in`, `team_capped` and `team_checkpoint`. The `data` of each is the fields of the core's `TeamEvent` variant of the same meaning, in camelCase and without its tag.

- `team_formed` holds the lead and the members, a copy of the preset's. It may hold `maxHandoffs`, `handoffApproval` and `checkpoints`. Without them a replay uses the default cap, `ask` and no rule.
- `handoff_proposed` also holds the `proposal` number and the member's `note`. `handoff_decided` is what a person's answer writes ([answering](answering.md)).
- A fanned-out member's `turn_finished` may hold its `result` (at most 16 KiB, ending in `…` when cut) and the `handoff` it asked for, `{to, note}`.
- A `failed` turn's `turn_finished` may hold `reason`: the agent's own words, untrusted. Control and bidirectional characters are taken out and credentials redacted. It is at most 1,000 characters. It is absent when the agent sent none.
- `team_checkpoint` is a checkpoint (`member`, `reason`, `checkpoint`) or, with a `decision`, the person's answer ([checkpoints](../team-checkpoints-v1/answering.md)).

An eleventh kind, `team_summary` (`thread`, `from`, `to`, `text`), keeps a model's summary of a range for `read_thread` ([the summary](../team-reading-v1/summary.md)). It is no team event, and a replay of the team ignores it.

Every kind is the owner's alone: a reader of a shared thread sees them inert.

## The bindings

The store keeps one A2A binding per member of a thread: the agent, the context, the task and the task state. The context is the one the agent assigned, adopted once. Two members never hold one context.
