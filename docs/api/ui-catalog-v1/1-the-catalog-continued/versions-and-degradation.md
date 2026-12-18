# A2A extension: UI catalog (v1): 1. The catalog (continued) (2 of 8)

[All parts](../1-the-catalog-continued.md)

#### Versions and degradation

**How an agent learns what the screen can ask.** From the catalog of the thread, in the two ways [section 5](../4-in-the-log/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)
already gives it: the `version` of the `ui-catalog/v1` metadata of every message (or of `get_ui_catalog`), and the catalog itself,
whose `Choices` schema lists the `type`s it takes. The agent may use a kind when the version is **7 or more**; testing the
`enum` is the same test and also covers a later version that adds more. A thread with no catalog, or with a version below 7,
is a screen that does not know them.

**An agent that knows only version 6**, or a thread below version 7, never meets them: it never uses a type it was not told,
so its forms are valid and are drawn as before. **A client that knows only version 6** is sent the same forms as before, by
an agent that read its version; it never receives a kind. Neither needs a change.

**When an agent wants a kind the screen does not have**, it asks in the version 6 form that is nearest, and then validates the
answer itself, by the same rules:
