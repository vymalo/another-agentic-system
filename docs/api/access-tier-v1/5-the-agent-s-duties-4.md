# A2A extension: access tier (v1): 5. The agent's duties, part 4

Part 4 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

| The message | Its tier |
|---|---|
| the **first message** of a thread that names none, and an MCP `start_job` | decided as above: none for a person with no cap, else the highest tier within the cap. There is no choice to continue |
| a message from the MCP surface to a thread whose job is **finished** | it starts a new job: decided as a first message, never the tier of the job before |
| an **edit** that names none | the tier of the message it replaces, capped and rounded down as an answer is |
| a **fork's first message** that names none | decided as a first message |

"The job's last chosen tier" is the tier of the person's newest message of the job (a message that names none sets none). A Stop &
send starts the next job under the tier of the newest of its messages that named one. A tier is never carried from one job to
the next: the message that starts a job sets it.

Next: [part 5](5-the-agent-s-duties-5.md).
