# A2A extension: child sessions (v1): 2. Activation, part 16

Part 16 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

Every task of a child context carries under the URI in `Task.metadata` the session it belongs to:
`{session, parentContextId, agent, description, keepOpen, round, by, state, closing}`, `config` when the session runs with one,
and `deleted: true` when it was deleted. `round` is its number, `by` who started it, `state` the session's state now (`working`,
`idle` or `closed`, as in the sessions object) and `closing` whether a close waits for the round to end. An activated stream of a round also carries this object on the status update that ends the round and on the
one where `closing` turns true. A round is an
ordinary A2A task: it streams its steps, text and usage as the parent does, and `GetTask`, `SubscribeToTask` and `ListTasks
{contextId}` read it. **`CancelTask` of a working round** stops it: a kept-open session goes idle, another closes.

A round the person starts runs under the access tier their message names ([`access-tier-v1.md`](../access-tier-v1.md)), capped by
the helper's own rules; a round the parent's model starts runs under the parent's.
