# Steps: the ledger that bounds the log

Part of [the steps extension (v1)](../steps-v1.md).

The job's ledger (`threads.job`, so every replica decides the same) remembers which steps are open and how many updates each logged.

| The step is | The report is | The log gets |
|---|---|---|
| not open | running or waiting | a `start`; the step becomes open |
| not open | an end | one `end` event (a step of one moment) |
| open | running or waiting | an `update`, while fewer than 4 were logged for it; else nothing |
| open | an end | an `end` with the path the step started with; the step is no longer open |

So a step costs at most 2 + 4 events however often the agent reports.

A job logs at most 2000 steps and tracks at most 256 as open. A report that would exceed either is dropped. Input and output add at most 2 MiB to a job ([bounds](io-bounds.md)).

When the agent's task ends, whatever it left open is forgotten with no event. The projection closes what it shows.
