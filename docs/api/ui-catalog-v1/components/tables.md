# Version 6: Table and KeyValue

Group 3 (`Table`, `KeyValue`, [`Stats`, `Chart`](stats-and-charts.md)) is what an agent shows when it has figures. None sends anything or holds state. A `Table`'s sort is the person's own view, never read by the agent.

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Table` | `columns` (required): `key`, `label`, `align` (`start` or `end`); `rows` (required): objects keyed by column key; `title` | 1 to 12 columns (key 1 to 64 letters, digits or `_.:-`; label 80); 0 to 200 rows of at most 12 cells; text cell 500 | a table; a header click sorts (ascending, descending, as it came) and says so in words |
| `KeyValue` | `pairs` (required): `key`, `value`; `title` | 1 to 50 pairs; key 120; text value 500 | a definition list; a yes or no is written as one, an unset value says so |
