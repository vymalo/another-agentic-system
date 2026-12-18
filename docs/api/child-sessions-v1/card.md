# Child sessions: 1. The card

Part of [child sessions (v1)](../child-sessions-v1.md).

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/child-sessions/v1",
 "description": "Runs its helpers as sessions a client can open, talk to and close.",
 "required": false,
 "params": {
   "agents": [
     {"name": "planner", "description": "Breaks a request into steps.",
      "config": {"maxTurns": {"min": 1, "max": 50},
                 "tools": ["read_output", "github__*"]}},
     {"name": "researcher", "description": "Looks things up on the web."}
   ],
   "maxOpen": 16
 }}
```

- `agents`: the helpers a session can start with, by name, each once, at least one. `description` is shown to the person (untrusted).
- `agents[].config`: optional, the options that helper takes and their [bounds](card-config.md), so a client can draw a form.
- `maxOpen`: most sessions open (working or idle) in a parent context, a whole number 1 to 256 (a whole double like `16.0` counts). Above 256 counts as no offer.

The orchestrator reads the card on every send, never cached. It uses the extension only when the URI matches exactly and `params` is well formed; unknown members are ignored. Bad `params` count as not listing it.

Two limits are not on the card:

- rounds working at once in a parent context (adam-rs: 4, at most `maxOpen`);
- rounds per session (adam-rs: 20).

 A round that only closes counts toward neither. Clients learn them from [refusals](refusals.md).
