# AG-UI binding: Reading a shared thread (6 of 9)

[All parts](../reading-a-shared-thread.md)

- `custom[<uri>] = {}` for each extension of the orchestrator's own the card lists, by exact URI: `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2`, `…/thread-tools/v1`, `…/steps/v1`, `…/mentions/v1`, `…/text-stream/v1`, `…/steer/v1` and `…/usage/v1` (ADR 0008, ADR 0036, ADR 0056; the key is the signal, so a client can flag an agent before it sends anything: an agent that does not list `ui-catalog/v2` is sent no catalog);

- `custom["https://agents.vymalo.com/a2a/extensions/access-tier/v1"] = {tiers, default, maxTier?}` only while the live card lists the
  extension with well-formed `params` (ADR 0061, [`access-tier-v1.md`](../../access-tier-v1.md)): `tiers` are the tiers the agent honours,
  lowest first (`plan`, `edits`, `auto`, `bypass`), `default` the one it works under when a message names none, and `maxTier`, the
  person's own, not the card's, the highest tier they may use of **this** agent over the roles that let them invoke it (absent when
  no role of theirs caps it; the document is per person and `no-store`). A card that lists
  the URI badly (a `default` that is not among the `tiers`, a repeated or unknown tier) is a card that does not list it: no key.
  The web draws its tier chip from this key, and shows none without it;
