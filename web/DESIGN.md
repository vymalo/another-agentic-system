# Chat surface: design brief

The owner, after trying the previous version: "It should feel like a classical chat, not a machine
to machine chat interface", "It should look like a gemini chat, with custom components … very cute
and simple", with the agent's steps always visible. A day later, on seeing it (2026-10-01): "The UI
is currently TOO google gemini-like… change the icon to something custom for us… The idea of the
logo is 'boring giant panda, tri-color'." So the structure stays (a classical chat) and the look is
ours: the panda, ink actions, one bamboo green, warm neutrals (see "Brand" and "Colour"). The same day the
steps left the conversation for the side panel, "the agents (and sub-agents) work better with a cleaner
interface" ("A turn", "Steps panel"). This brief
is the contract the components in `src/` follow; the screenshots in `e2e/__screens__/`
(`pnpm screens`) show the result and are embedded below; they are drawn from the mock server, so the agents, titles and
wording in them are the mock's.

## References

Studied on [Refero](https://refero.design) on 2026-09-30, full screen images viewed. We take the
structure, not the branding.

| Reference | What we took |
|---|---|
| ChatGPT, conversation ([2ed2ffc3](https://refero.design/pages/2ed2ffc3-95b2-417c-a3fa-df50f4cb22e4)) | Centered reading column around 760 px; title in a minimal top bar with the actions on the right; a disclaimer line under the composer; ink (near-black) for the primary action; **the model picker**: a button in the top bar that names the choice ("GPT ⌄") and opens a menu of one row per model, a name with a line under it and a check on the current one (our agent picker, see "Agent picker") |
| Claude ([f42e56ca](https://refero.design/pages/f42e56ca-6f9d-45b8-b501-ce30add0f259)) | "Reply to Claude…" placeholder for the next turn; the model named inside the composer; warm neutrals |
| Meta AI ([6c1e2ac6](https://refero.design/pages/6c1e2ac6-e65a-4290-8ae5-81ad61ea200a)) | The assistant's avatar once above its turn, then prose; generous spacing between turns |
| Copilot ([d81060e5](https://refero.design/pages/d81060e5-9955-4fb2-a8d6-b4ccaa97c312)), Grok ([0ac86436](https://refero.design/pages/0ac86436-063a-45a1-a04d-81042b245675)) | A composer with a soft shadow and chips inside it; a two-line greeting (statement, then a muted question) |
| Cursor agents (flow [9922](https://refero.design/flows/9922): [16261b66](https://refero.design/pages/16261b66-bd9b-4403-94da-7d88c4c15157), [8b09e132](https://refero.design/pages/8b09e132-8a3e-4c4b-b8cf-617b51ba3129), [d7a49941](https://refero.design/pages/d7a49941-aef5-4f63-8d48-a6e66930e104)) | An agent's steps as quiet single lines ("Completing setup", commands in monospace in a light box) between its messages; the follow-up composer names the model |

What we reject: bordered cards around every event, uppercase "ARTIFACT" badges, raw JSON names
(`pull_request`), status lines repeating the agent's words, a filled user bubble, decorative
gradients and glows (the fade under the scroll and the shimmer of "starting" are function, not
decoration).

### What we left behind

The first version took its look from Gemini and Bard; the owner found it too much like them
(2026-10-01, quoted above). The structure those screens taught is still ours; their look is not.

| Reference | What we took then | What we do now |
|---|---|---|
| Gemini, home ([965e3a7f](https://refero.design/pages/965e3a7f-d7dc-45ae-8cc1-12025b10b1fd), [6994cae8](https://refero.design/pages/6994cae8-03f9-4ef0-9fb5-95a45469cf52)) | Quiet left sidebar (New chat, Recent), a centered greeting over one pill-shaped composer, lots of air; a faint radial glow behind the greeting | The sidebar, the greeting and the composer stay. The glow is gone (a plain canvas) and the greeting is "What should we get done?" under the panda |
| Gemini, conversation ([dc0889ae](https://refero.design/pages/dc0889ae-1e9f-49de-8465-5d810e0d6f18)) | The user's words in a soft grey bubble on the right; the answer as plain prose under a small label, no bubble; a floating rounded composer with a round send button | Same, in warm neutrals; the round send button is ink, not blue |
| Bard, dark ([195db751](https://refero.design/pages/195db751-c533-4953-9247-824167e79f03)) | Dark mode: near-black canvas, the sidebar one step lighter, the four-pointed sparkle as the assistant's avatar | A warm near-black canvas (`#141614`); the avatar is the agent's own letter, the panda is the product's |
| Material blue accent, the sparkle's blue-to-pink gradient, a pastel tile behind it | `#0b57d0` / `#a8c7fa`, `#131314` / `#1b1c1e` | Ink for actions and one bamboo green (`--brand`) for what is ours |

## Brand

The mark is a **boring giant panda, in three colours**: bamboo green `#3F7341`, ink `#161D17`, cream
`#FAF7EF`; half-closed eyes, a bamboo leaf in its mouth. It is the owner's drawing, traced to one SVG
(`public/brand/panda.svg`, a 512 viewBox, about 12 KB, exactly three fills, clipped to a disc, no outer
ring). The fills do not change with the colour scheme. Decision (owner, 2026-10-01): **the full mark
at every size**, with its body and bamboo; a head-only drawing was made and is not shipped.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/desktop-dark-empty-thread.png">
  <img src="e2e/__screens__/desktop-light-empty-thread.png" alt="A new chat: the panda mark over the greeting “What should we get done?”, a line on what the chosen agent, Coder, does, a message box and four suggestion chips. The thread list on the left is empty." width="640">
</picture>

*The mark in the sidebar lockup and over the greeting of a new chat.*

| Where | What |
|---|---|
| Sidebar lockup | the mark at 28 px and the wordmark `another·agentic`: lower case, Inter 600, 15 px, tight tracking, the dot in `--brand` (`components/brand/panda-mark.tsx`) |
| New chat | the mark at 72 px (96 px from `sm`) over the greeting |
| Tab icon | `src/app/icon.svg` and `favicon.ico` (16, 32, 48 px): the same drawing framed 1.25 times closer and cropped to a circle round the face, because at 16 px the whole body is a smudge and the face is still a panda |
| iOS | `src/app/apple-icon.png`, 180 px: the mark on a full square of the green (iOS fills transparency with black) |
| Install | `src/app/manifest.ts`: `another·agentic`, theme `#3F7341`, icons `public/brand/icon-192.png`, `icon-512.png` and the maskable `icon-maskable-512.png` (the mark inside the 80 % safe circle, on the green) |
| Browser chrome | `viewport.themeColor`: white in light, `#141614` in dark |
| README | the repository README shows `public/brand/panda.svg` at 96 px |

`pnpm brand:icons` (`scripts/brand-icons.mjs`) regenerates `icon.svg`, `favicon.ico`, `apple-icon.png` and
the three manifest icons from `public/brand/panda.svg`, rendered by the Chromium Playwright already
pins; `components/brand/brand-assets.test.ts` holds the files to three fills, no `<image>`, no
`<script>`, 16 KB and the right pixel sizes.

**The panda is the house, not an agent.** An agent is a 28 px circle with the first letter of its
name (Inter 600, 13 px) on one of six sober tints (sage, sand, slate, clay, plum, teal), chosen by a
stable hash of the agent's id, so an agent keeps its colour everywhere (`components/brand/agent-avatar.tsx`;
every letter is at least 4.5:1 on its tint, light and dark). It is `aria-hidden`: the name is text
beside it. The orchestrator's own lines (checks, CI) keep their step icons. The panda itself has no name.

## Token ring

*Added 2026-10-09 ([ADR 0056](../docs/architecture/09-architecture-decisions.md)).* The owner asked for "a token gauge
(LibreChat-like ring)": how full the model's context is while an agent works, and what a thread spent, with what each sub-agent
spent counted apart. LibreChat puts its ring by the input, where the next call's context is written; so do we.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/mobile-dark-usage-ring.png">
  <img src="e2e/__screens__/mobile-light-usage-ring.png" alt="A finished thread on a phone. Beside the round Send button, a small ring filled about four fifths in amber; above it the Token usage popover: the agent's last call filled 82 % of the context, then the thread's tokens by model and by who spent them, Adam, the sub-agent Researcher and the asked agent Reviewer." width="320">
</picture>

*The ring and its details on a phone, from the web's mock server.*

- **The ring**: a 36 px round ghost button just before Stop or Send, a 20 px ring drawn on `--border`, its arc in `--muted-foreground`,
  `--warning` from 80 % and `--destructive` from 95 %. It says how full the context of the **agent's latest call** is; the colour is
  never the only cue (the button's name says the percentage and the numbers). No window known: the track alone.
- **The details**: the menu surface (`--popover`, 12 px radius, the composer's shadow), 320 px at most and never wider than the phone
  less 32 px, opening upward and aligned to the ring's end. A line on the last call, then two compact tables (12 px, numbers in
  tabular figures): by model, and by who spent it (agent, sub-agent, asked agent, each named). Words, not a chart.
- **Nothing when there is nothing**: no ring for a thread with no usage, for an agent that does not report it, or where there is no
  composer (a read-only view).

## Type, spacing, radii

- Inter (variable, self-hosted via `@fontsource-variable/inter`), system monospace for code.
- Scale: 12 (meta), 13 (steps, chips), 14 (UI), 16/1.7 (prose and messages), 18 (top bar title),
  28/1.25 (greeting). Weights 400 and 500, 600 for titles only.
- Spacing on a 4 px grid: 4 between a step's parts, 8 inside chips, 16 inside cards, 28 between
  turns.
- Radii: 6 (inline code, small chips' inner), 12 (cards, code blocks), 20 (bubbles), 24 (composer),
  full (pills, icon buttons, avatar).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- Layout
- The thread list
- Search
- Agent picker
- Tools
- Sending while the agent works
- Usage page
- My tool servers
- My prompts
- Prompts in the message box
- The agent's own commands in the message box
- Mentions
- Panel
- A turn
- Fork and branch
- A thread's description
- Read only, all threads and no access
- Steps panel
- Asked agents
- Subagents
- Colour
- Motion
- Accessibility
- A surface that needs a newer version of the app
- Choices and the person's answers
- Cards and Mermaid
- Code and math in an answer
