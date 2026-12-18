# File refs: refusals

Part of [file refs](../file-refs-v1.md).

A message goes whole or not at all. One part the card does not take refuses it with `unsupported`, and nothing goes out. That holds when:

- the card does not list the type of a data part or a file;
- a file goes to a card without `file-refs/v1`;
- the message is not text (a session start, a session close or an A2UI action).

The same rules hold on the compact signed wire, with the parts in the input's `message.parts` as A2A JSON. The error says which rule failed and never names a file, id or type of the person's.

## What the orchestrator does not do

- It reads no file and makes no link.
- It writes no id or name in a log; a line holds counts only.
- It does not check the file exists; the application does that before it commits the message.
