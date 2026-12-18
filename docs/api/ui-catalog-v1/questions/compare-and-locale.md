# Comparing decimals, dates, trimming and locale

Decimals are **compared as exact decimals**, never through floating point (`1000.5` is above `1000`). A value is **on the step** when it is `minValue` (or `0` when there is none) plus a whole, possibly negative, number of `step`s exactly. With `step: "0.5"` from `0`, `250.5` is on it and `250.25` is not. From `-5` by `2.5`, `-2.5` is on the step. `step` is above zero.

A date is a **calendar day, not an instant**: no time, no zone, the same day everywhere. No one converts it (building it from a local time and sending the UTC form is wrong). Dates compare as text.

**Trimming.** The **client** trims what a person typed; the **receiver never trims**: a value with white space is `grammar`. **Locale.** The wire form never depends on it: a decimal has a point, a date is `YYYY-MM-DD`. A client may *display* a comma or a written-out day as long as it sends the wire form.
