# A person's prompt library (v1): The variables, part 4

Part 4 of [A person's prompt library (v1): The variables](the-variables.md).

| Kind | Members besides `id`, `question`, `help`, `type`, `required` |
|---|---|
| `single` | `options` (2 to 12), `allowOther`, `default`, `multiple` (only `false`) |
| `multiple` | `options` (2 to 12), `allowOther`, `default`, `multiple` (only `true`), `min`, `max` |
| `select` | `options` (2 to 50), `allowOther`, `default`, `multiple`, `min`, `max` (these two only with `multiple: true`) |
| `text`, `longText` | `default` |
| `confirm` | `yesLabel`, `noLabel`, `default` |
| `number` | `minValue`, `maxValue`, `step`, `unit`, `default` |
| `scale` | `from`, `to` (required), `fromLabel`, `toLabel`, `default` |
| `date` | `minDate`, `maxDate`, `default` |
| `rank` | `options` (2 to 12, no `image`), `default` |

Next: [part 5](the-variables-5.md).
