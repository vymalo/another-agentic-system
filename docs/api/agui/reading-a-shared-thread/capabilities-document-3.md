# AG-UI binding: Reading a shared thread (7 of 9)

[All parts](../reading-a-shared-thread.md)

- `custom["https://agents.vymalo.com/a2a/extensions/commands/v1"] = {commands: [{name, description, argumentHint?}]}` only while the
  live card lists the extension with well-formed `params` (ADR 0079, [`commands-v1.md`](../../commands-v1.md)): the agent's own prompt
  templates, sorted by name and each once, a hint only where the card has one. A card that lists it badly (no `commands`, an empty
  list, a name that is empty, has whitespace or starts with `/`, a blank description, a hint that is not a string) is a card that does
  not list it: no key. The web draws its `/` menu from this key and shows none without it;
