# AG-UI binding: The agent's checks artifact (6 of 14)

[All parts](../the-agent-s-checks-artifact.md)

- **Unavailable.** With no CI required, a thread that is held while the verifier is out was held for the verifier: it
  failed, refused the request, asked for input nobody can give, or did not answer in time. The subagent ends with
  `SUBAGENT_ERROR` (`code: "verifier_failed"`, the hold's message), before the interrupt that asks the user what to do.

- **A client that joins** while the verifier is out gets its `SUBAGENT_STARTED` in the preamble (after the worker's, if it
  is open), so the `SUBAGENT_FINISHED` that follows closes something the client knows.

- **The verdict** is the `vymalo.check` card with `source: "verifier"`; `findings` are the verifier's words, untrusted,
  capped at 20 items and 16 KiB, and rendered as text.

The goldens [`verify-verifier-green`](../../examples/agui/verify-verifier-green.agui.json) (findings once, then green: attempt
2 of 3, four subagents) and [`verify-verifier-red`](../../examples/agui/verify-verifier-red.agui.json) (three attempts, then
`checks_failed`), with their `run-` and `connect-` variants, are this section as streams; the reference client reads all of
them in CI.

Example run input, three attempts lowered to two:
