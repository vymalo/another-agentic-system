# A2A extension: UI catalog (v1): 1. The catalog (continued) (3 of 8)

[All parts](../1-the-catalog-continued.md)

| Kind | In version 6 |
|---|---|
| `confirm` | a `single` question with two options, `yes` and `no`, the safe one as the `default` |
| `number` | a `text` question; its `help` says the unit and the bounds, and the agent reads the text as a decimal |
| `scale` | a `single` question with one option per point (at most 11), the end points carrying the words |
| `date` | a `text` question whose `help` says `YYYY-MM-DD` |
| `rank` | a `text` question whose `help` lists the options with a number each and asks for the numbers in order |

**The version limits the agent, not the client**: a client of version 7 draws a kind whatever version its thread has recorded (the case `"threadVersion": 6` of `surfaces`).
