# Prompts: variable kinds

Part of [the variables](variables.md).

| Kind | Members besides `id`, `question`, `help`, `type`, `required` |
|---|---|
| `single` | `options` (2-12), `allowOther`, `default`, `multiple` (only `false`) |
| `multiple` | `options` (2-12), `allowOther`, `default`, `multiple` (only `true`), `min`, `max` |
| `select` | `options` (2-50), `allowOther`, `default`, `multiple`, `min`, `max` (only with `multiple: true`) |
| `text`, `longText` | `default` |
| `confirm` | `yesLabel`, `noLabel`, `default` |
| `number` | `minValue`, `maxValue`, `step`, `unit`, `default` |
| `scale` | `from`, `to` (required), `fromLabel`, `toLabel`, `default` |
| `date` | `minDate`, `maxDate`, `default` |
| `rank` | `options` (2-12, no `image`), `default` |
