# The harness

`World` takes a `Setup`:

| Field | Meaning |
|---|---|
| `gate` | the verification gate the instances start threads under |
| `reviewer` | the script of an optional third agent, `reviewer`, that plays the verifier. `verified_by_reviewer(script)` is the verifier goldens' world |
| `extra` | fake agents by id, which a person may mention and an agent may ask. Read one with `World::agent(id)` |
| `asks` | the `AskLimits` the instances check an ask against; the owner's defaults without it |
| `titles`, `descriptions` | give the instances the title and description task (`AppConfig.tasks`), endpoint `default`, which `World.model` (a `ScriptedModel` holding only that endpoint) answers. Without them the stack asks no model, a thread keeps the first words and has no description |

`Node` is an application instance without HTTP or a dispatcher. It can run an `InboxWorker` and play a surface or the agent.

A test that kills an instance calls `TestInstance::crash`, then `World::lapse_leases(owner)`, which lapses the dead owner's claims by hand so another instance takes them over at once. A lease is 60 s, so a scenario's log is that of an undisturbed run, whatever the machine does.
