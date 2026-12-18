# Steps: icons

Part of [the steps extension (v1)](../steps-v1.md).

`icon` is one of `agent`, `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `web`, `git`, `test`, `file`, `tool`, `opencode`.

`opencode` marks the step that hands work to OpenCode over ACP. A client draws OpenCode's logo, or a terminal-agent glyph where it may not, and the label says what the step does.

Any other value is ignored. The step stays, without an icon.

A call of an MCP server's tool is labelled `server__tool` (`github__list_commits`), the name the model knows. This is an adam convention, not a member. A client MAY draw it as words ("List commits"), with the server's mark or a glyph of its own, and keep the label for whoever debugs. The icon vocabulary does not change.
