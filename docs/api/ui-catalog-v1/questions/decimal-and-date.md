# The decimal and the date

A `number` is **a decimal string, never a JSON number**, in the question (`minValue`, `maxValue`, `step`, `default`) and in the answer. An A2A server holds metadata numbers as doubles, so `0.1`, `12.50` or sixteen digits would not come out as they went in. A string does, and the receiver reads it with its own decimal type.

| | Grammar | Notes |
|---|---|---|
| decimal | `-?(0\|[1-9][0-9]{0,14})(\.[0-9]{1,6})?` | ASCII digits only; a minus sign, never a plus; a point, never a comma; no leading zero (`05`), exponent (`1e3`), space or thousands separator; at most 15 digits before the point and 6 after. Zero has no sign: `-0`, `-0.0`, `-0.000000` are refused. `2.50` is allowed and equals `2.5`. Also refused: `1.`, `.5`, `+1`, `1,5`, a space or line break anywhere, a non-ASCII digit (`٣`, `３`) |
| whole number (`scale`) | `0\|[1-9][0-9]?` | `7`, never `07` or `7.0` |
| date | `YYYY-MM-DD` | year 0001 to 9999, two-digit month and day, **a day that exists** in the proleptic Gregorian calendar (`2028-02-29` yes; `2027-02-29`, `2026-04-31` no) |
