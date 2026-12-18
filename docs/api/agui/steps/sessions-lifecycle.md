# Child sessions: two lifecycles

![Card states and subagent states of a session](sessions-lifecycle.svg)

The **card** is `working` while a round runs or waits for the person (also after a `blocked` report), `idle` when a round ended and none runs, and `closed` after `child_session_closed`, never back. It starts `working` when `child_session_opened` names a round, else `idle`. The **subagent** is open from a start to its end; a session has one per report that follows an end, and `child_session_closed` changes the card only.
