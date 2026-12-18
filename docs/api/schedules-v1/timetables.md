# Schedules (v1): timetables

Part of [A person's schedules (v1)](../schedules-v1.md).

- **`cron`** is five fields (minute, hour, day of month, month, day of week). A field takes `*`, a number, `a-b`, a step (`*/n`, `a-b/n`) and lists. Months and weekdays may be names; Sunday is `0` or `7`. When both day fields are restricted, a day matches if either does. `zone` is `UTC` (the default) or an IANA zone such as `Europe/Paris`.
- **`at`** is one future instant. The schedule fires once, is spent, and stays listed until deleted.

A time a clock change skips runs once, late. A time it repeats runs once.
