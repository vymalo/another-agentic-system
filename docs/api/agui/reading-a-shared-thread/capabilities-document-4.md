# AG-UI binding: Reading a shared thread (8 of 9)

[All parts](../reading-a-shared-thread.md)

- `custom["https://agents.vymalo.com/a2a/extensions/child-sessions/v1"] = {agents: [{name, description, config?}], maxOpen}` only
  while the live card lists the extension with well-formed `params` (ADR 0072, [`child-sessions-v1.md`](../../child-sessions-v1.md)): the
  helpers a person may start a session with, each with the options it takes and their bounds when its entry lists them, and the
  most sessions open at once in one thread. A card that lists it badly (no agent, a name twice, a `maxOpen` that is not a whole
  number of at least 1) has no key; a malformed `agents[].config` is no config for that helper, which stays offered. The web draws
  its start form from the name and description alone today; the `config` is carried for a later screen;

- `custom["https://a2ui.org/a2a-extension/a2ui/v1.0"] = {supportedCatalogIds}`, only when the live card lists that exact
  URI (ADR 0013, ADR 0075: one dialect; `…/a2ui/v0.9.1` is not detected). `supportedCatalogIds` are the catalogs the web
  renders, not the agent's: `["https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"]`.
