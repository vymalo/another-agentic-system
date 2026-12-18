# Thread search: what `seq` names

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

The `seq` of a message hit is the log position of that message. For `role: person` it is the person's `user_message`. For `role: agent` it is the agent's final `agent_message`. Open the thread at it with `getThreadHistory?since=<seq>`, as for a `#m-<seq>` link.

A title or description hit has no `seq` and opens the thread as usual.

A client that can anchor any message by `seq` goes there. A client may anchor only the person's messages (the web draws the id `m-<seq>` for those alone). For an agent's answer it goes to the last person's message whose `seq` is at or before the hit's `seq`. That is the message that started the turn the answer belongs to.

The client SHOULD wait for the transcript to be drawn before it decides that no message has the exact `seq`.
