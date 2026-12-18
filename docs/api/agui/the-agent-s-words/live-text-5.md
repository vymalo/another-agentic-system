# AG-UI binding: The agent's words (10 of 11)

[All parts](../the-agent-s-words.md)

- **What a surface does.** It gives the overlay live text only once the log has been folded up to what it held when the
  connection opened (`App::thread_feed` yields no piece before that; `Connect::caught_up`), and, on a run response,
  only once the run is being written: a piece during the replay would be attributed to an old invocation. Both the run
  response and the connect stream carry live text; the pieces of other threads are never yielded.
  The golden is [`examples/stream.feed.json`](../../examples/stream.feed.json) (a log and live pieces in the order a
  connection heard them, which no real run can pin down, so it is written by hand) and its stream
  [`agui/stream.agui.json`](../../examples/agui/stream.agui.json): `START(msg-3, vymalo.live)`, three `CONTENT`
  (`offset` 0, 3, 10), then for the log's message `CONTENT ""` `{offset:18, final:true}` and `END{final:true}` with
  `id: 3`; the status that repeats the words says no more. The reference client reads it as one message, `msg-3`,
  with the whole text.
