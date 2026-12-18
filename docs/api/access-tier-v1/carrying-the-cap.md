# Access tier: carrying the cap

Part of [6. Messages the orchestrator sends](orchestrator-messages.md).

A capped person's message may find a card that offers no tier. There is no tier to pin, but the cap still binds. The cap is:

- logged on the `user_message` (`tierCap`) and kept on the job (`Job.tier_cap`);
- carried by every row written for that message: the delegation, steer, held Stop and send text, redelivery, action and rework;
- written as `tierCap` beside `tier` on the outbox rows, and as `ui_action.tierCap`.


At the send the dispatcher reads the live card. No tier listed: the plain message. Tiers listed by then: the highest within the lower of `default` and the cap. A coder redeployed with the extension while a capped job is queued never runs at its own `auto`.

If the card no longer honours the pinned tier, nothing is sent and the job fails. The person's limit is never replaced by the agent's default.

An inherited tier is rounded down to what the live card honours, never raised. A card that lists no extension, or no tier that low, gets **422** "start a new chat" before anything is written.

The role cap is checked at every write: named, inherited (a lowered cap lowers it) and decided. The dispatcher has no principal, so a rework goes under the tier or cap already pinned. When the registry cannot place the agent as an answer is written, the answer keeps the job's tier lowered to the cap. If the job has no tier, it keeps the cap alone.
