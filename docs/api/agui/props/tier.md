# Access tier

`forwardedProps["vymalo.tier"]` on the run that carries the message (ADR 0061). It is `plan`, `edits`, `auto` or `bypass`, spelled exactly. `null` or no member means none, and anything else is **400**. It goes with the run's one new message (a stop and a fork's first message included), checked before any write. Contract and refusals: [`access-tier-v1.md`](../../access-tier-v1.md). Log, frames and what the agent gets: [tier frames](tier-frames.md).

**422** when the tier is above what the caller's roles allow (`auth.roles.<role>.maxTier`) or the thread's agent does not honour it by its **live** card (`this agent does not take the tier 'plan'`). A card that cannot be read is **503**.

A message that names none is sent under none, unless the person's roles cap the tier for this agent. Then it gets the highest tier the agent offers that is not above the lower of its default and the cap (422 `this agent has no tier your role allows` if none). An answer to a blocked job continues the job's tier. The tier is lowered to the cap and rounded down to what the card honours. When it cannot be kept, the answer is 422 `start a new chat`. With no message to carry it (an action, a cancel, an attach) the member is checked for shape and ignored with a warning.

