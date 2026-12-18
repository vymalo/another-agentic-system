# Identity (v1): purpose and roles

Part of [A2A extension: identity (v1)](../person-v1.md).

## Purpose

An agent acting for a person must know who they are without their e-mail. The orchestrator sends a short-lived signed assertion with each message, holding a pseudonym stable for one person and one agent. The agent checks the signature against the orchestrator's published keys. The assertion is a statement, not a permission: the agent decides what to do with it.

## Who does what

| Part | Does |
|---|---|
| Orchestrator | Signs one assertion per message for agents whose live card lists the extension. Publishes the public keys. Reads the GitHub link at the send when the deployment names the agent |
| Agent | Lists the extension. Verifies the assertion against the keys at `iss` and refuses one that fails a rule |
| Deployment | Names the agents told more than the pseudonym (`person.agents`) and holds the keys (`person.signing`) |

