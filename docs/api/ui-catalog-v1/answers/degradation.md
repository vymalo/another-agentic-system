# Versions and degradation

**How an agent learns what the screen can ask:** from the `version` in the `ui-catalog/v1` metadata of every message (or of `get_ui_catalog`). It can also read the catalog, whose `Choices` schema lists the `type`s it takes. It may use a kind at **version 7 or more**. Testing the `enum` is the same test and also covers later versions. A thread with no catalog, or below 7, is a screen that does not know them. An agent or client that knows only version 6 never meets a kind, and neither needs a change.

**When an agent wants a kind the screen lacks,** it asks in the nearest version 6 form. It validates the answer itself by the same rules:

| Kind | In version 6 |
|---|---|
| `confirm` | a `single` with two options, `yes` and `no`, the safe one as `default` |
| `number` | a `text` question; `help` says the unit and bounds; the agent reads the text as a decimal |
| `scale` | a `single` with one option per point (at most 11), the end points carrying the words |
| `date` | a `text` question whose `help` says `YYYY-MM-DD` |
| `rank` | a `text` question whose `help` numbers the options and asks for the numbers in order |

**The version limits the agent, not the client.** A client of version 7 draws a kind whatever version its thread has recorded (the `"threadVersion": 6` case of `surfaces`, [next page](unknown-kinds.md)).
