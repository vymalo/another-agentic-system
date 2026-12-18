# Version 6: Stats and Chart

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Stats` | `tiles` (required): `label`, `value`, `delta`, `trend` (`up`, `down`, `flat`); `title` | 1 to 12 tiles; label 80; value 40; delta 40 | tiles with the value large and the change beside an arrow and its word (`Up`, `Down`, `Unchanged`) |
| `Chart` | `type` (`bar`, `line`, `pie`), `labels` and `series` (required): each series a `name` and `values`; `title`, `caption`, `unit` | 1 to 24 labels of 40 characters (a pie: at most six and one series); 1 to 4 series (name 60), each with a value per label, at most a trillion, each 0 or at least 1e-6 in size; unit 20 | an SVG named for what it shows, a legend naming each series, and the data behind a **Data** disclosure |

Rules JSON Schema cannot say, all the web's (rule `schema`, the whole surface refused): a `Table`'s column keys are unique; each series of a `Chart` has a value for each label; a `pie` has one series, none negative and at least one above zero. Series colours are the page's `--chart-1` to `--chart-4` tokens, at least 5 to 1 on the card in both schemes (WCAG, computed 2026-10-11); words and legend carry the meaning without them.

The JSON is in [`version-6-data.json`](../../examples/ui-catalog/v1/version-6-data.json).
