# Access tier

`forwardedProps["vymalo.tier"]` on the run that carries the message (ADR 0061): `plan`, `edits`, `auto` or `bypass`, spelled exactly (`null` or no member: none); anything else is **400**. It goes with the run's one new message (a stop and a fork's first message included), checked before any write. Contract and refusals: [`access-tier-v1.md`](../../access-tier-v1.md). Log, frames and what the agent gets: [tier frames](tier-frames.md).

**422** when the tier is above what the caller's roles allow (`auth.roles.<role>.maxTier`) or the thread's agent does not honour it by its **live** card (`this agent does not take the tier 'plan'`). A card that cannot be read is **503**.

A message that names none is sent under none, unless the person's roles cap the tier for this agent: then the highest tier the agent offers that is not above the lower of its default and the cap (422 `this agent has no tier your role allows` if none). An answer to a blocked job continues the job's tier, lowered to the cap and rounded down to what the card honours (422 `start a new chat` when it cannot be kept). With no message to carry it (an action, a cancel, an attach) the member is checked for shape and ignored with a warning.

