# A2A extension: child sessions (v1): 6. Closing a session, part 7

Part 7 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

- It activates the extension on every message to an agent whose live card lists it well formed, and the capabilities document says
  so: `custom[<URI>] = {agents: [{name, description, config?}], maxOpen}` ([`agui.md`](../agui/reading-a-shared-thread.md#capabilities-document)). It reads
  each helper's `config` into its offer, a malformed one being no config for that helper, and nothing shows it to the person
  yet: the web draws the start form from the name and description alone.
- On `opened`, on a session it finds in a sessions object, or on the answer to a person's `start`, it makes a **child thread** under the parent, bound to the child
  context the event names, and follows each round as an observed job: the round's steps, text and usage go to the child thread's
  log only.
- The parent's log records the session's opening, reports and closing; a fork of the parent does not take its sessions. A
  session the agent reports as deleted is closed in the parent's log, and its child thread is kept, readable, taking no message
  ([section 6](6-closing-a-session.md#6-closing-a-session)).

Next: [part 8](6-closing-a-session-8.md).
