# Questions: check codes for values and files

Part of [questions (v1)](../questions-v1.md).

Part of [the checks](7-checks-and-codes.md).

| Code | When |
|---|---|
| `description_too_long` | a `description` over 2,000 characters |
| `not_a_number` | a `number` value that is not a decimal string |
| `below_min`, `above_max` | a number or a day before `min`, or after `max` |
| `off_step` | a number that is not `min` plus a whole number of `step`s |
| `not_a_date` | a `date` value that is not a real day in `YYYY-MM-DD` |
| `wrong_type` | a media type `mediaTypes` does not allow |
| `file_not_in_thread` | a file id of another thread or of no file |
| `too_many_files` | more files than `maxFiles` |
