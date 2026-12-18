# Projects: tier and model servers

Part of [the fields](fields.md).

**The access tier.** `tier.ceiling` is the highest [access tier](../access-tier-v1.md) a message in the project may be sent under. `tier.default` is the tier a message that names none is sent under. Order: `plan` < `edits` < `auto` < `bypass`. [Chat resolution](chat-resolution.md) reads them. A project grants no tier: its ceiling only lowers what the role and the agent's card allow.

**The model servers.** `modelServers` is an ordered list of ids of model servers the caller holds (OpenAI-compatible servers a person adds, owner's row 26). The project carries ids, never a URL, key or credential: an id that looks like a URL is 400 `bad_model_servers`. A project's chats use them; a chat may name its own and an agent may have its own ([the order](chat-resolution.md)). What an id names is not defined here ([open](../../architecture/09-architecture-decisions.md)); only that the id is the caller's, else 422 `unknown_model_server`.
