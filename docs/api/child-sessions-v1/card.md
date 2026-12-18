# Child sessions: the card

Part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/child-sessions/v1",
 "required": false,
 "params": {
   "agents": [
     {"name": "planner",
      "config": {"maxTurns": {"min": 1, "max": 50}, "tools": ["read_output", "github__*"]}},
     {"name": "researcher", "description": "Looks things up on the web."}
   ],
   "maxOpen": 16
 }}
```

| Member | Meaning |
|---|---|
| `agents` | The helpers a session can start with, by `name` (not blank, each once, at least one). `description` is shown to the person, untrusted as all card text. |
| `agents[].config` | Optional: the options that helper takes and their bounds, so a client can draw a form for `start.config` and `edit` ([its format](card-config.md)). |
| `maxOpen` | The most sessions open (working or idle) in one parent context: a whole number from 1 to 256 (`16.0` counts). A parent thread notes every session it ever had, so 257 or more cannot be honoured: it counts as no offer. |

The card is read on every send, never cached. The extension is used only when the URI matches exactly and `params` are well formed (a `maxOpen` above 256 is not). Unknown members are ignored.

The agent keeps two limits off the card. One is rounds **working** at once in one parent context (adam-rs: 4, at most `maxOpen`). The other is rounds of one session (adam-rs: 20). A round that only closes counts toward neither. Clients learn them from [the refusals](6-closing-a-session.md#7-refusals).
