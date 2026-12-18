# Live text: offsets and rules

- **`offset`** is the number of UTF-16 code units already said before the delta (a browser's unit). A client keeps `text.slice(0, offset) + delta`. An offset that is not the length of what it holds (a final that replaces it) is the only way text goes backwards. Pieces are placed on the way in by **UTF-8 byte** offset, the agent's unit.
- **Never a resume point.** A live frame has no `id:`, and an open one does not hold back the `id:` of a log event. A client that reconnects with its last `id:` gets the text so far from the sender's refresh (within a second) or the final message. **A cut connection forgets its live messages.**
- **A message opens at its beginning.** Only a piece that starts at offset 0 and says something opens one. A client that joins mid-stream sees nothing until the text comes round again (a second at most). The final message is the fallback.
- A piece that arrives before the agent's invocation is open is held and said after the event that opens it. At most 32 are held, and they are dropped when the run closes. A piece for a reply the log already said, or one just closed, is late and dropped.
- A reply stops growing on the screen at 256 KiB; the final message has the rest.
- **Metadata** `metadata["vymalo.live"]`: `START` `{}`. `CONTENT` `{offset}`, and `{offset, final: true}` on the log's final message. `END` `{final: true}` on the log's final message, plus `purpose: "working"` when the log marked it working text. `END` is `{abandoned: true}` for a message given up. Absent on frames the projection makes by itself.
