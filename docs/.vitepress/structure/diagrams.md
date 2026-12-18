# Diagrams

Part of [the structure](../STRUCTURE.md).

**Figures are small hand-written SVG files next to the page.** They are under 20 KB, readable on dark and light, in system sans-serif. Embed one with `![alt](file.svg)`; the alt text says what the figure shows. They carry what a paragraph on a structure, flow, sequence or comparison would. Do not add one for its own sake.

**Mermaid** is for what an SVG cannot reasonably be. It is drawn by `vitepress-mermaid-renderer` 1.2.3 with `mermaid` 12.3.0, both pinned in `docs/package.json` (*verified 2026-11-27*); copy `docs/.vitepress/theme/mermaid.ts` and `mermaid.css` into a site that uses `@vaam-apps/vitepress-md3`. `config.ts` needs no Mermaid setting.

**Every Mermaid diagram names itself** with `accTitle:` (one short line) and, on larger ones, `accDescr:`. The house form is `Interaction: …` for a sequence diagram and `Lifecycle: …` for a state diagram. `tools/docs-check` fails on a diagram under `docs/` with no `accTitle`, and finds a diagram by the exact line ```` ```mermaid ````, so never title that fence.
