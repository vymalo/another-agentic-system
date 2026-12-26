# Providers

- **`checkpoint`** (`src/team.rs`, `TeamTools`, ADR 0074): a running team member asks the person to look. Listed only on a team thread, and only to the one member of the caller's agent that runs a turn outside a fan-out. Test: `tests/team_checkpoint.rs`.
- **`read_thread`** (`src/read.rs`, `ReadTools`, ADR 0074). A team member reads its thread, or a child thread of it, a page at a time, or asks for a model summary (`include: "summary"`). The tool is read only. It is offered to the thread's addressed agent while it runs a member still on the team. Every result carries a `notice`, because the text is data. Test: `tests/team_read.rs`.
- **`memory_read`, `memory_save`, `memory_forget`** (`src/memory.rs`, `MemoryTools`, ADR 0091). The thread's agent uses its person's notes, when the person's grant and the thread's switch both allow it. Each call is a step, and a call whose step cannot be written is not made. Added by the binary only with a `memory` section. [The contract](../../../../docs/api/memory-v1/tools.md). Test: `tests/memory.rs`.
- **`project_chats`, `project_propose`** (`src/line.rs`, `LineTools`, ADR 0139): the agent of a person's line in a shared project finds a chat and suggests it. Listed only on a line whose person is in the project now. The application takes a chat's title and readers from the chat, so a trick in a title names nothing the person cannot read ([the line](../../../../docs/api/shared-projects-v1/line.md)). Test: `tests/project_line.rs`.

## A default server's `loading`

The relay marks each tool of a server whose `toolServers[].defaultFor` names the calling agent with `_meta["thread-tools/v1"].loading: "eager"` (`LOADING_EAGER` in `relay.rs`). An agent that starts lean keeps that server's tools in its first request and loads the others on demand ([the contract's `_meta` table](../../../../docs/api/thread-tools-v1/attached-servers-and-the-relay-slice-8.md)). A person's own server, and the same server called by another agent, say nothing. Test: `a_default_server_says_loading_eager_for_the_agents_it_is_a_default_of` (`tests/relay.rs`).

**A server that takes the person's stamp** is told the thread's owner and the calling agent, and is left out of a GitHub run. One with an address per agent is served from the Kombi's own form (`App::tool_bindings`), read at each request, and never attached: [the person's stamp](../../../../docs/api/thread-tools-v1/person-stamp.md). Tests: `tests/stamped_relay.rs`.

**A signed server with an address per agent** (`signing.perAgent`) serves the agent's creator alone, in a thread nobody else has written in. [The signature names no agent](../../../../docs/api/config/tools/tool-servers-signed-per-agent.md). Tests: `tests/signed_per_agent_relay.rs`.
