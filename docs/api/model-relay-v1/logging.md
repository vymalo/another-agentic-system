# Model relay: 7. What is logged

Part of [model relay (v1)](../model-relay-v1.md).

Never a prompt, an answer, a tool argument or a reasoning text. Per call, one structured line and one trace span hold. Thread, job, agent, caller, our model id, the upstream endpoint's name, status, duration, request size in bytes, token counts and outcome. No setting logs bodies. If one is ever wanted it is its own decision.

A test plants a sentinel in a prompt, a tool argument and a model answer and searches everything the system keeps or says (log, export, every frame, log line, metric, table), as `dev/tools-e2e.sh` does for a configured secret.
