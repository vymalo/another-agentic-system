# The pieces to copy

Part of [the structure](../STRUCTURE.md). In `docs/.vitepress/theme/`:

- **`in-depth.ts`**: the container, a small markdown-it block rule with no dependency. In `config.ts`: `markdown: { config: (md) => { md.use(inDepth); yourOwnHook(md); } }`. An unclosed block logs a build warning naming file and line.
- **`extras.css`**: the sidebar width and the block's style (both colour schemes, from the md3 tokens); `import "./extras.css"` in `theme/index.ts`.
- **Group icons**: in `config.ts`, `md.use(groupIconMdPlugin)` and `groupIconVitePlugin({ customIcon })` in `vite.plugins` (the names of `terminal`, `sh`, `docker`, `compose`, `helm`, `kubectl`, `kubernetes`, `cargo` and `rust` are ours); in `theme/index.ts`, `import "virtual:group-icons.css"`.
- Optional: `in-depth.test.mjs` (`node --test`, run by CI) and the `check-docs.mjs` check that fails on an unclosed `::: in-depth`.

**The sidebar** is 320px wide from 960px and 360px from 1440px, where the layout is capped (`--vp-sidebar-width`, 272px by default). VitePress derives the content's offset, the local nav and the fixed sidebar from that one variable. Under 960px it is a drawer, unchanged.

**For agents that read the site:** `llms.txt`, `llms-full.txt` and a `.md` per page, from `vitepress-plugin-llms` 1.15.0 (pinned; a Vite plugin, no network at build).
