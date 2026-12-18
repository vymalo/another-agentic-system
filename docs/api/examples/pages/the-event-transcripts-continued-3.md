# Golden event transcripts: The event transcripts (continued), part 3

Part 3 of [Golden event transcripts: The event transcripts (continued)](the-event-transcripts-continued.md).

- **Consumers:** `web/mock/golden.test.ts` drives every scenario through the mock server's AG-UI routes
  and requires the connect stream to be the golden `agui/<name>.agui.json` below, so the mock tells the
  same story, `a2ui` included (a surface, the question, and the action that answers it through
  `forwardedProps.a2uiAction`), the four `verify-*` scenarios (the gate, with the agent's own checks and with a
  verifier agent; the web renders their cards since MVP slice 4, and the mock plays the verifier as a subagent) and `ci` (the
  mock plays the CI reports too; the web renders the card since MVP slice 8). The web renders the AG-UI goldens, not these event logs: see the next section.
