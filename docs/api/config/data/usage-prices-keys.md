# Every key: usage prices

| Key | Type, default |
|---|---|
| `usage.prices.models[]` | at most 256 entries: `provider` (optional, 1 to 128 bytes), `model` (1 to 128 bytes) and three **decimal strings**, all required: `input` (per million input tokens not read from a cache; **tokens written to a cache are input tokens**), `cachedInput` (per million tokens read from a cache; a model with no discount says its `input` again), `output` (per million output tokens; **reasoning tokens are output tokens**). A usage line matches the entry with the **same provider** (an absent `provider` matches a line that reports none, only those) **and exactly the same model**: no case folding, no prefix. Two entries for one provider and model are refused, naming the first |
| `usage.prices.sandbox.cpuCoreHour`, `.gibHour` | **decimal strings**, both required in the block: the price of one CPU core and of one GiB of memory for one hour, applied to what the pod *requested* for the time the commands took. Absent block: sandbox lines are **unpriced** |
