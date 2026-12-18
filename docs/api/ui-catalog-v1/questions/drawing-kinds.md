# Drawing the kinds, and what a client checks

A client **validates before it sends** and holds the button, with the reason in words next to the control, until every question is valid. The receiver checks again ([receiving an answer](../answers/receiving.md)): a form is only as trustworthy as the client that drew it.

| Kind | Control | Must |
|---|---|---|
| `confirm` | two radio buttons, yes first, in a `radiogroup` | name the group with the question; arrows move; choose the safe answer when there is a `default`; never tell a state by colour alone; when optional, a **Clear answer** control |
| `number` | a text box (`inputmode="decimal"`, not a browser number box: its locale and exponent forms are not this grammar) with the `unit` beside it | take only the grammar and say it in the error ("Use digits and a point, like 12.5"); say the bound or step broken ("The most is 1000 EUR"); the unit is in the control's name |
| `scale` | the points as radio buttons in a `radiogroup` | each point's number is its name; `fromLabel` and `toLabel` describe the first and last point (`aria-describedby`), not name them; arrows move; at most 11 points fit a phone by wrapping; when optional, **Clear answer** |
| `date` | a native date control with `min` and `max` (or a text box that says the format) | send the control's own `YYYY-MM-DD`, nothing built from a `Date`; say the bound broken |
