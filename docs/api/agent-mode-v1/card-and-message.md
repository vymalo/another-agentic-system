# Agent mode: the card and the message

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/agent-mode/v1",
 "required": false,
 "params": {"modes": [{"name": "build", "title": "Build", "description": "Make the change."},
                      {"name": "plan", "title": "Plan", "description": "Read and plan, change nothing."}],
            "default": "build"}}
```

`name` is the word that travels; `title` and `description` are for the person; `default` is one of the names. The card is read live on every send, never cached. A card whose `params` do not have this shape is read as "not listed".

## The message

The URI is activated in `A2A-Extensions` and `message.extensions`, and `message.metadata[URI] = {"mode": "<name>"}`. A message that picks nothing activates nothing and has no member: the orchestrator never sends the agent's own `default`.

`vymalo.mode` is also adam's run-context key (`CONTEXT_MODE`), as `vymalo.model` is. It lives in adam's run and never meets the AG-UI `forwardedProps` key of the same name.

## The capabilities document

`GET /api/agents` and the AG-UI capabilities will list the modes the live card lists, each `{name, title, description}`, and the `default`; nothing when it lists none. A client draws a switch only for an agent that offers one.
