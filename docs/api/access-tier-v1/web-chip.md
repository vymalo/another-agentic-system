# Access tier: the web chip

Part of [access tier (v1)](../access-tier-v1.md).

The web draws a chip beside the tools picker, only when the selected agent's capabilities document has `custom[<uri>]`. Otherwise nothing: no disabled control, no placeholder.

- **Offer.** The agent's `tiers` up to the person's `maxTier` for the selected agent, each with its one-line meaning ([tiers](tiers.md)).
- **Before a pick.** It shows what the message runs under, marked default, and sends no tier. Without a cap that is the agent's `default`; with a lower cap it is the tier the orchestrator will use (the highest within the lower of default and cap), so the chip never shows a tier the message does not get.
- **After a pick.** It sends that tier with every message of the thread and with an edit. A fork continues with the pick of its source thread. The choice is a per-person convenience kept in the browser; the orchestrator keeps no choice of the thread.
- **Stale pick.** A remembered tier the agent no longer honours, or the cap no longer allows, is forgotten and the chip says so. While the card cannot be read (no chip drawn) the remembered tier is still sent, and the orchestrator decides.
- **Read-only.** A thread the person may read and not change has no chip.
- **Badge.** A message shows the tier it was sent under: at once for a picked tier, for a decided one when the page next reads the log.

The screens are the web's own (`pnpm screens`), listed in [As built](as-built.md).
