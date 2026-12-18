# AG-UI binding: The agent's words (8 of 11)

[All parts](../the-agent-s-words.md)

- **`offset`** is the number of UTF-16 code units already said before the delta (the unit of a browser's strings), so
  a client keeps `text.slice(0, offset) + delta` and an offset that is not the length of what it holds (a final that
  replaces it) is the only way text goes backwards. The pieces themselves are placed by **UTF-8 byte** offset on the
  way in, the unit the agent counts in.

- **Never a resume point.** A live frame has no `id:`, and one that is open does not hold back the `id:` of a log
  event: it is not in the log. A client that reconnects with its last `id:` is told the text so far again by the
  sender's refresh (within a second), or the final message, and the new connection starts from nothing: **a cut
  connection forgets its live messages**.
