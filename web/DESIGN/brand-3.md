# Brand, continued

Part of [Brand](brand.md).

`pnpm brand:icons` (`scripts/brand-icons.mjs`) regenerates `icon.svg`, `favicon.ico`, `apple-icon.png` and
the three manifest icons from `public/brand/panda.svg`, rendered by the Chromium Playwright already
pins; `components/brand/brand-assets.test.ts` holds the files to three fills, no `<image>`, no
`<script>`, 16 KB and the right pixel sizes.

**The panda is the house, not an agent.** An agent is a 28 px circle with the first letter of its
name (Inter 600, 13 px) on one of six sober tints (sage, sand, slate, clay, plum, teal), chosen by a
stable hash of the agent's id, so an agent keeps its colour everywhere (`components/brand/agent-avatar.tsx`;
every letter is at least 4.5:1 on its tint, light and dark). It is `aria-hidden`: the name is text
beside it. The orchestrator's own lines (checks, CI) keep their step icons. The panda itself has no name.

