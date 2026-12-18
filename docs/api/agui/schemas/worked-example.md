# Worked example: an ask

`ask.events.json` as a viewer reads it; `examples/agui/ask.agui.json` is generated from it and a test pins this listing to it.

```text
RUN_STARTED          {threadId, runId:"run-1", protocolVersion:"1.0"}
STATE_SNAPSHOT       {snapshot:{thread:{state:"queued", title, target:{agentId:"plain"}}}}
TEXT_MESSAGE_START/CONTENT/END {messageId:"evt-1", role:"user", delta:"ask about branches", metadata:{"vymalo.actor":{type:"user", name:"alice@example.com"}}}   id: 1
SUBAGENT_STARTED     {subagentRunId:"sub-2", name:"plain"}
ACTIVITY_SNAPSHOT    {messageId:"evt-2", activityType:"vymalo.status", content:{status:"working"}}
STATE_SNAPSHOT       {snapshot:{thread:{state:"working", …}}}                                 id: 2
TEXT_MESSAGE_START/CONTENT/END {messageId:"st-3", role:"assistant", name:"plain", delta:"Which branch?", subagentRunId:"sub-2"}
ACTIVITY_SNAPSHOT    {messageId:"evt-3", activityType:"vymalo.status", content:{status:"input_required"}}
SUBAGENT_FINISHED    {subagentRunId:"sub-2", outcome:{type:"suspended", interruptIds:["int-3"]}}  id: 3
STATE_SNAPSHOT       {snapshot:{thread:{state:"blocked", …}}}
RUN_FINISHED         {runId:"run-1", outcome:{type:"interrupt", interrupts:[{id:"int-3", reason:"input_required", message:"Which branch?", subagentRunId:"sub-2", responseSchema:{…}}]}}   id: 4
```

The answer, `main`, opens `run-5` (`id: 5` the user triad, `6` working, `7` a `vymalo.artifact`, `8` `SUBAGENT_FINISHED sub-2`, `9` `RUN_FINISHED{success}`). Then `sub-2` starts again, the same A2A task continuing.
