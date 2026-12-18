# A person's prompt library (v1): The variables, part 3

Part 3 of [A person's prompt library (v1): The variables](the-variables.md).

`bad_variable` carries `at`: `variables.<i>` and, when a member is to blame, `.<member>` (an option: `variables.<i>.options.<j>` and `.<member>`). The
rules are tried in this order, **the first that fails is the error**: (1) the variable is an object; (2) members that no question has, and `show`
(alphabetical); (3) `type` is one of `single`, `multiple`, `select`, `text`, `longText`, `confirm`, `number`, `scale`, `date`, `rank` (absent is `single`);
(4) members that this kind does not take, in the table below (alphabetical); (5) each member's own type and bounds, in the order `id`, `question`, `help`,
`required`, `options`, `multiple`, `allowOther`, `default`, `min`, `max`, `yesLabel`, `noLabel`, `minValue`, `maxValue`, `step`, `unit`, `from`, `to`,
`fromLabel`, `toLabel`, `minDate`, `maxDate` (inside `options`, option by option: `value`, `label`, `description`, `icon`, `recommended`); (6) the rules
between members: `multiple` against `type`, the number of options, option values unique, `min` against `max` against the options, and `default` last.

Next: [part 4](the-variables-4.md).
