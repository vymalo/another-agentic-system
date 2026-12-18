# A2A extension: UI catalog (v1): Version 7: more kinds of question (6 of 12)

[All parts](../version-7-more-kinds-of-question.md)

Decimals are **compared as exact decimals**, never through floating point: `1000.5` is above `1000`, and `0.1 + 0.2` is `0.3`.
A value is **on the step** when it is `minValue` (or `0` when the question has none) plus a whole number of `step`s, exactly
(`step: "0.5"` from `0`: `250.5` yes, `250.25` no; the count of steps may be negative: from `-5` by `2.5`, `-2.5` is on the step). `step` is above zero. A date is a **calendar day, not an instant**: it has no
time and no zone, it is the same day everywhere, and no client or receiver converts it (a client that builds it from a local
time and sends the UTC form is wrong). Dates compare as text, which is right because the form is fixed-width.

**Trimming.** The **client** trims what a person typed before it builds the answer (a person's stray space is not a mistake worth
a refusal); the **receiver never trims**: a value with white space in it is `grammar`. **Locale.** The wire form never depends on
locale: a decimal always has a point and a date is always `YYYY-MM-DD`. What a client *displays* may follow the viewer's locale
(the point may be shown as a comma by a client that converts on the way in and out, a day may be written out in the viewer's
language), as long as what it sends is the wire form.
