# AG-UI binding: Suggestions (4 of 8)

[All parts](../suggestions.md)

- **When the thread is created**: `forwardedProps["vymalo.tools"]: ["websearch"]` on the run that creates it. The creation commit
  holds the `user_message`, then the `tools_attached` event, so the first message sent to the agent already has the set.
- **Afterwards**, in any state of the thread: `PUT /api/threads/{threadId}/tools` with `{"servers": [ids]}` (`putThreadTools`,
  the whole set wanted; the same set again writes nothing). What differs from what the thread has is one `tools_attached` and
  one `tools_detached`.

AG-UI says it as it says a [title](../a-person-starts-sends-and-closes-a-session/titles.md#titles), because the set is a member of `snapshot.thread` (`thread.tools`, the ids, sorted;
**no member when there are none**), and as a card, because attaching a search to a conversation is a thing that happened in it:

```
RUN_STARTED run-1
STATE_SNAPSHOT {thread: {state: "queued", title: "…", target: {…}}}
TEXT_MESSAGE_START … TEXT_MESSAGE_END                                  # the user_message
STATE_SNAPSHOT {thread: {…, tools: ["websearch"]}}                     # the tools_attached event (seq 2)
ACTIVITY_SNAPSHOT {messageId: "evt-2", activityType: "vymalo.tools", content: {attached: ["websearch"], at}}
SUBAGENT_STARTED …
```
