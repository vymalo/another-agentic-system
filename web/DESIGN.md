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

## Parts

- [References](DESIGN/references.md)
- [Brand](DESIGN/brand.md)
- [Token ring](DESIGN/token-ring.md)
- [Type, spacing, radii](DESIGN/type-spacing-radii.md)
