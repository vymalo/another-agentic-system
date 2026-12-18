# AG-UI binding: The agent's words (9 of 11)

[All parts](../the-agent-s-words.md)

- **A message opens at its beginning.** Only a piece that starts at offset 0 and says something opens one, so a
  client that joins mid-stream sees nothing until the text comes round again (at most a second), and the final
  message is its fallback. A piece that arrives before the agent's invocation is open is held (at most 32, dropped
  when the run closes) and said after the event that opens it; one for a reply the log already said, or one that
  closed a moment ago, is late and is dropped. A reply stops growing on the screen at 256 KiB and the final message
  says the rest.

- **One stream at a time.** A second reply starting while one is open ends the first as given up: the agent's words
  before a tool call are persisted with their own id, so the first is normally in the log by then.
