# AG-UI binding: Forks (10 of 13)

[All parts](../forks.md)

- **In:** `forwardedProps["vymalo.mentions"]` on the run that carries the message (the [inbound table](../reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)).
  The references are the person's, read as sent: the label is the text at its offsets, **UTF-16 code units**, and the
  orchestrator never rewrites the text.
- **Log:** `user_message.mentions`, the references exactly as sent, written only after the checks. A message sent while a job
  runs adds its mentions to that job's set of mentioned agents (the agents the addressed agent may ask); a Stop & send carries
  them to the next job, with their offsets moved by what stands in front of the message in the joined text.
- **Out:** `TEXT_MESSAGE_START.metadata["vymalo.mentions"]` of the user message, the same array, so a screen draws the chips
  from the offsets and the labels it already has. The label is the person's text and the agent's name is not in it: a screen
  that wants the name looks the agent up by `agentId` in the agent list.
- **To the agent:** only when its live card lists `mentions/v1` (the capabilities document says so under `custom`, so the
  composer can warn before sending); any other agent is sent the text as it is.
