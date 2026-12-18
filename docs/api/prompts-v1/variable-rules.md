# Prompts: the order variable rules are tried

Part of [the variables](variables.md).

The first rule that fails is the error:

1. The variable is an object.
2. Members no question has, and `show` (alphabetical).
3. `type` is `single`, `multiple`, `select`, `text`, `longText`, `confirm`, `number`, `scale`, `date` or `rank` (absent is `single`).
4. Members this kind does not take, per the [table](variable-kinds.md) (alphabetical).
5. Each member's own type and bounds, in the order `id`, `question`, `help`, `required`, `options`, `multiple`, `allowOther`, `default`, `min`, `max`, `yesLabel`, `noLabel`, `minValue`, `maxValue`, `step`, `unit`, `from`, `to`, `fromLabel`, `toLabel`, `minDate`, `maxDate`. Inside `options`, option by option: `value`, `label`, `description`, `icon`, `recommended`.
6. Rules between members: `multiple` against `type`, the number of options, unique option values, `min` against `max` against the options, and `default` last.
