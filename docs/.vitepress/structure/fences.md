# Code fences and status icons

Part of [the structure](../STRUCTURE.md).

**Title a fence that shows a file or a terminal.** `vitepress-plugin-group-icons` 1.8.2 (pinned; *verified 2026-11-27*, MIT) puts an icon before the title, written in the info string: ```` ```yaml [orchestrator.yaml] ````, ```` ```sh [terminal] ````, ```` ```toml [Cargo.toml] ````. A fence that is a JSON message or a command's output has no title.

**Group real alternatives** (two ways to do one thing) in a `::: code-group`, one titled fence each (`[sha256sum]`, `[python3]`). Never group a request with its response, a command with its output, or steps in sequence.

Icons come from the bundled `@iconify-json/logos` and `@iconify-json/vscode-icons` sets by name; nothing is fetched at build time. **Never configure a URL icon.**

## Status tables

The icon always comes with its word in the cell (`✅ built`), then the facts.

| Icon | Word | Means |
|---|---|---|
| ✅ | built | every side named is built, and a `dev/` scenario ran it against the pinned real agent image (a scripted model is fine) |
| ⚠️ | partial | the cell says what is missing |
| ❌ | not supported | |
| 🚧 | planned | in progress or planned |
| 🧪 | experimental | every side built, but the halves have met only mocks |
| ➖ | n/a · retired | |
| 🔒 | needs a role | needs a permission or a role |

The legend is also on the site's reference index. The icons are literal emoji, so they read the same on GitHub.
