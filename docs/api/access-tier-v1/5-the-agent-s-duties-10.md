# A2A extension: access tier (v1): 5. The agent's duties, part 10

Part 10 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

Each agent decides what its own children may do: its sub-agents ([ADR 0050](../../architecture/09-architecture-decisions.md)), a
process it starts, an agent it asks. How it limits them is its business and its vendor's. A2A delegation stays plain.

Why: a permission that flows down a delegation needs every agent on the way to understand it, and the first one that does not
makes the model false or the delegation impossible. It would tie what the orchestrator sends to one vendor's idea of a permission,
and make it hard to swap adam-rs for kagent or any other A2A agent. The orchestrator cannot see inside a task either, so it could
not enforce it. The price is real: a person who picks `plan` trusts the agent they talk to to keep its helpers to it
([duty 1](5-the-agent-s-duties.md#5-the-agents-duties)). The log shows what each agent did. The thread's own agent is different: it is the one the person
talks to, and what the orchestrator sends it on the person's behalf continues the person's choice.
