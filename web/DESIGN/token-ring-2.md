# Token ring, continued

Part of [Token ring](token-ring.md).

*The ring and its details on a phone, from the web's mock server.*

- **The ring**: a 36 px round ghost button just before Stop or Send, a 20 px ring drawn on `--border`, its arc in `--muted-foreground`,
  `--warning` from 80 % and `--destructive` from 95 %. It says how full the context of the **agent's latest call** is; the colour is
  never the only cue (the button's name says the percentage and the numbers). No window known: the track alone.
- **The details**: the menu surface (`--popover`, 12 px radius, the composer's shadow), 320 px at most and never wider than the phone
  less 32 px, opening upward and aligned to the ring's end. A line on the last call, then two compact tables (12 px, numbers in
  tabular figures): by model, and by who spent it (agent, sub-agent, asked agent, each named). Words, not a chart.
- **Nothing when there is nothing**: no ring for a thread with no usage, for an agent that does not report it, or where there is no
  composer (a read-only view).

