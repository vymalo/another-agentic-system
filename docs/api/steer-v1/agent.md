# Steer: what the agent does

1. Accept only when the task is `submitted` or `working` and in the message's `contextId`. Otherwise refuse ([refusals](refusals.md)).
2. Add the message to the task's input **in the order received**, and read it at **its next step** (its next model turn at the latest), never mid tool call. It is the person's words, not an abort: that is `CancelTask`.
3. **Never lose an accepted message.** A task about to complete with an unread steer takes another step first. An agent that cannot promise this (already in its final state) refuses.
4. **Deduplicate by `messageId`** and answer as for a first delivery.
5. Answer with the task in its **current, non-terminal state**: the first event is the `Task` (`working`) or a status update of it. The agent MAY end the stream there. Results go on the stream that started the task.

## What the orchestrator does with the answer

A first event naming the same task, non-terminal: delivered. Anything else (an error, a terminal state, another task, no event) is a refusal: the message is kept and sent after the turn.

An `input-required` or `auth-required` task is not served by this extension: a plain A2A message by `taskId` answers it.
