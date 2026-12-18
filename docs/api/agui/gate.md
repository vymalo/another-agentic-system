# Verification gate

A thread whose gate requires a source is not `done` when the agent says `completed`. The orchestrator checks the work and sends the agent back with the findings while attempts are left. Only then does it finish (ADR 0018). A viewer sees one run across all the attempts.

- [Flow and states](gate/flow.md), [cards](gate/cards.md)
- Policy: [layers and the `vymalo.gate` key](gate/policy.md), [sources](gate/policy-sources.md)
- The agent's `checks` artifact: [fields](gate/checks-artifact.md), [pre-existing failures](gate/preexisting.md)
- Verifier: [as a subagent](gate/verifier.md), [abandoned or unavailable](gate/verifier-ends.md)
- CI: [results](gate/ci.md), [order and rendering](gate/ci-render.md)
