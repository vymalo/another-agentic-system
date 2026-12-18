# Projects (v1): The fields of a project: The model servers

Part 8 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

### The model servers

`modelServers` is an **ordered list of ids** of model servers the caller holds (OpenAI-compatible servers a person adds, the owner's row 26). **The
project carries the ids and never a URL, a key or any credential**: an id that looks like a URL is 400 `bad_model_servers`. A project's chats use
them; a chat may name its own, and an agent may have its own ([the order](the-fields-of-a-project-10.md#what-a-chat-is-run-with)). **The object an id names is not defined by this
page** (see [Open](../../architecture/09-architecture-decisions.md)); the page fixes only that a server
is named by id and that the id is the caller's (else 422 `unknown_model_server`).

Next: [Clean-up](the-fields-of-a-project-9.md).
