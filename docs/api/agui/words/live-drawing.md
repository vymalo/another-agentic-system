# An interface while it is written

The third lane beside [live text](live-text.md) and [live reasoning](reasoning-live.md): an A2UI surface that the agent has not finished. The agent sends it as [`kind: "a2ui"` chunks](../../text-stream-v1/drawings.md). No frame here is a resume point, and none is in the log.

| What happened | Frames |
|---|---|
| A piece of drawing `D` completes a line that changes surface `s` | `ACTIVITY_SNAPSHOT{messageId:D, activityType:"a2ui-surface", replace:true, subagentRunId, content:{a2ui_operations:[createSurface, updateComponents]}, metadata:{"vymalo.actor", "vymalo.live":{}}}`. It says the surface **whole, as it stands** |
| The log's `ui_surface` names `s` | The usual [surface snapshot](../a2ui.md), under its own `messageId`. It **replaces** the drawing. Nothing says that the drawing is over |
| The agent gives `D` up, a line is not a message of `s`, or the invocation or run closes with no `s` in the log | `ACTIVITY_SNAPSHOT{messageId:D, content:{a2ui_operations:[deleteSurface]}, metadata:{"vymalo.live":{abandoned:true}}}`, before the frame that closes the invocation or run |

## Rules for a client

- **Draw a surface by its `surfaceId`**, not by its `messageId`. The drawing and the log's surface then hold the same place.
- **Keep what is on the screen** when a live snapshot does not pass your validator. The log's surface says what is right.
- **Take no action from a drawing.** The thread does not have the surface yet, so an action on it is refused.
- **Do not store it.** A client that draws no unfinished interface ignores every `a2ui-surface` with `vymalo.live`.

Up to eight drawings may be open. A drawing never touches a surface that the log already holds.
