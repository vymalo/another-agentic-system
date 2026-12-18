# The timers of a hand-off

The commit that writes `handoff_proposed` arms two inbox rows: `HandoffExpiry`, `expiresAfter` seconds out, and `HandoffAuto`, `autoAfter` seconds out when the preset says `after`. Under `auto` the proposal is decided in the same commit, so none is armed.

**The log decides; a timer is only a wake-up.** It holds a proposal number. When it fires, the orchestrator replays the team's log and asks whether that proposal still waits.

| The proposal | What happens |
|---|---|
| Waits | The system writes `handoff_decided{auto}` or `{expired}` under the key `handoff-decided:<n>`, the key of a person's answer. An `auto` also routes. After an expiry the thread stays blocked and the floor is the person's. |
| Does not wait (answered, decided by the other timer, ended by a message, replaced) | The timer is stale: its row is finished and nothing is written. |

A person's answer thus cancels both timers. Two replicas, a restart or a redelivery write one decision.

The expiry is 30 minutes. The key `teams.approvalExpiry` is not built.
