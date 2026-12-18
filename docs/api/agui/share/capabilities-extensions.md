# Capabilities: extension keys

- `custom[<uri>] = {}` for each of the orchestrator's own extensions the card lists, by exact URI: `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2`, `…/thread-tools/v1`, `…/steps/v1`, `…/mentions/v1`, `…/text-stream/v1`, `…/steer/v1` and `…/usage/v1`. The key is the signal: a client can flag an agent before it sends anything.
- `custom["https://agents.vymalo.com/a2a/extensions/access-tier/v1"] = {tiers, default, maxTier?}`, only while the live card lists the extension with well-formed `params` (ADR 0061, [`access-tier-v1.md`](../../access-tier-v1.md)).
  - `tiers` are the tiers the agent honours, lowest first (`plan`, `edits`, `auto`, `bypass`); `default` is the one it works under when a message names none.
  - `maxTier` is the person's own, not the card's: the highest tier they may use of **this** agent. Absent when no role caps it.
  - A card that lists it badly (a `default` not among the `tiers`, a repeated or unknown tier) has no key; the web draws its tier chip from this key.
- `custom["https://agents.vymalo.com/a2a/extensions/commands/v1"] = {commands: [{name, description, argumentHint?}]}`, only while the live card lists the extension with well-formed `params` (ADR 0079, [`commands-v1.md`](../../commands-v1.md)): the agent's prompt templates, sorted by name, each once, a hint only where the card has one. A card that lists it badly (no `commands`, an empty list, a name that is empty, has whitespace or starts with `/`, a blank description, a hint that is not a string) has no key. The web draws its `/` menu from it.
