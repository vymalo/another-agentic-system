# Asks: nesting and joining

- **Nesting stays whole.** The core ends an ask and then the asks it asked, so the projection ends what runs under an ask **before** the ask's own end. It uses `SUBAGENT_FINISHED` with `result: {status: "canceled"}`, deepest first. The reference client requires this order. The child's own `ask_finished` is its activity again with what the core said.
- **An ask the log does not end** when its asker's invocation ends is canceled with it. That covers a copy cut mid-ask and a log the core did not close. The activity says `canceled` ("the asking task ended") and the subagent ends, deepest first, before the invocation, so no spinner stays.
- **An ask that outlives a suspended invocation** (the agent waits for the person while its ask runs) suspends with it. It says its end later, in a run of its own, as the activity alone.
- **A client that joins** while asks run gets their `SUBAGENT_STARTED` in the preamble, parents first, after the invocation's and the sub-agent steps'.
- **Not the worker.** The asked agent's own words, steps and artifacts never appear as the thread's: only its end does, in `ask_finished`. Its `branch` and `checks` never reach the gate. The activity is a card, not a message; the asker says what it made of the answer in its own words.
