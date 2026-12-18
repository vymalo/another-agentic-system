# MCP servers: what AG-UI says

AG-UI says it as a [title](titles.md), because the set is a member of `snapshot.thread` (`thread.tools`, the ids, sorted, **no member when none**), and as a card:

```
STATE_SNAPSHOT {thread: {…, tools: ["websearch"]}}                     # the tools_attached event (seq 2)
ACTIVITY_SNAPSHOT {messageId: "evt-2", activityType: "vymalo.tools", content: {attached: ["websearch"], at}}
```

`content` is `{attached?, detached?, at}`: one of the two members, the ids that came or went ([schema](../schemas/activities.md)).

- A live viewer reads the snapshot and the card where the event is in the log, or in a producer-initiated run `run-<seq>` that holds both.
- A late viewer reads the whole replay with the set as it was at each event; the preamble at a cursor says the set at the cursor.
- The set belongs to the conversation: a new job keeps it, and a fork keeps the servers its copied log left attached minus those its agent may not use, which the fork's log detaches.
- **Ids only**: no name, URL or credential. The screen knows each server's name and icon from `GET /api/tool-servers`; what the agent is told is [`attached`](../../thread-tools-v1/the-message.md#the-attached-member).
- An agent whose card lacks `thread-tools/v1` is told nothing; the set is still the thread's, and the screen says so before the person sends.
