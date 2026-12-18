# The team push (ADR 0074)

`build_team_push` builds the text a member is told at the start of its turn. Pure: no store, model or clock.

- `PushInput` holds the member, its `MemberHistory`, a `PushCursor` (`delivered_through`, `briefed`), the brief, the `PushEntry` values, the `TeamLedger` and a `PushBudget`.
- It returns a `TeamPush`: the text, its estimated tokens, the cursor to keep once the turn is accepted, and what it shortened or left out.
- An agent that keeps its history gets only entries after the cursor, none of its own. `orchestrator-sends` gets the history each turn.
- The core writes each label from author and kind. Each entry line after the first gets two spaces of indent, as in a fork's history.

## Budget

The budget is never exceeded. Over it: the notes and results whole, the 8 newest whole, and one 400-character line per older entry with a pointer to `read_thread`. Still over: the oldest go. `PushBudget::halved` gives the one retry. The live state ends the push, at most 1 KiB (`team_live_state`). `estimate_push_tokens` counts a quarter of the UTF-8 bytes, rounded up.

## `read_thread` (`src/team/read.rs`)

`read_scope` allows a thread or its same-person child. `StepsFold` builds labelled entries. `ReadInclude` is `steps` or `summary`. `page_steps` cuts pages; `window_start` reads a long thread from its newest end. `summary_range`, `summary_prompt` and `SummaryCache` are the summary's rules; `TeamSummaryData` is the `team_summary` event (`tests/team_read.rs`).
