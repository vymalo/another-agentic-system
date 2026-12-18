# Access tier: 6. Messages the orchestrator sends

Part of [access tier (v1)](../access-tier-v1.md).

Some messages continue the person's work without the person writing them. Each goes out under the job's last chosen tier: the tier of the person's newest message of the job. So the agent does not run it at its own wider `default`. A rework of an `edits` job is sent at `edits`.

| The message | Its tier |
|---|---|
| Gate rework: failed check, CI report, verifier findings, a timer that ends a wait | The job's last chosen tier |
| Delegation of an A2UI action | The same, capped by the person's role `maxTier`, checked against the live card |
| An answer to a blocked job; an MCP message to an unfinished job | The same, capped by the role of whoever gives it, rounded down to what the live card honours, never raised |
| A web message that names none; a first message; MCP `start_job`; a fork's first message | [Decided](no-tier-named.md): there is no choice to continue |
| An MCP message to a finished thread | A new job, decided as a first message |
| An edit that names none | The replaced message's tier, capped and rounded down as an answer is |

A message that names none sets none. A Stop and send starts the next job under the tier of the newest of its messages that named one. A tier never carries from one job to the next.

The cap travels even when no tier could be decided: [carrying the cap](carrying-the-cap.md).
