# A2A extension: thread tools (v1): A person's own servers, part 4

Part 4 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

- **`tools/list`.** The definition is read, a **fresh lease** is taken from the broker, and the server is listed through a
  client that judges every connection. Tools are named `<id>__<tool>` as above, with these differences: the tool's
  `annotations` are **dropped** (a stranger's hints are not believed), its `description` is cut at **2 KiB** and its `title`
  at **256 bytes**, it has no `icons`, and `timeoutSecs` is 65 (60 s, the call's bound, plus the margin of 5; a person cannot
  set it yet). **A stranger's listing is bounded**: the client reads at most 10 pages and 200 tools and at most 4 MiB of any
  one response; a tool whose input schema is over 64 KiB of JSON, one named with the credential it was lent and every tool past
  the 200th are left out, and an output schema over 64 KiB is dropped (the log says how many, never which). A server that
  cannot be used is left out and logged by id and reason, never silently: see the table.

Next: [part 5](a-person-s-own-servers-5.md).
