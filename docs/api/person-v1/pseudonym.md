# Identity (v1): the pseudonym

Part of [A2A extension: identity (v1)](../person-v1.md); the claims are in [the assertion](assertion.md).

`sub = base64url(HMAC-SHA256(subjectKey, "identity/v1" 0x00 agent-id 0x00 owner))`, no padding. It is derived, so the orchestrator keeps no table, and it differs per agent, so two agents cannot join their records of one person. The e-mail never leaves the orchestrator. Never rotate `person.subjectKey`: a new key makes everyone a new person to every agent.
