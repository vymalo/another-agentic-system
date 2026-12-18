# The orchestrator's configuration file: Roles and permissions (5 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `thread.delete` | Delete one's own thread, which **erases** it: the thread and the threads made from it by an edit, with their log, their files and their links (`DELETE /api/threads/{id}`, [ADR 0043](../../../architecture/09-architecture-decisions.md)); forks are kept. It takes no scope (the only thread a person can erase is their own) and **does not need `thread.write`**: a person who may only read may still erase their own data. **A deployment that lists its roles does not get it by itself**: a role written before this permission existed has no `thread.delete` until it is added (the built-in `user` and `admin` have it, so a deployment that configures no roles needs nothing), and a person whose role lacks it is refused (403 `forbidden`) whatever the id. A deployment can withhold it on purpose, for a legal hold for instance: **the people of such a role are erased by the operator**, in the database and in the artifact store, because nothing in the application will. What stays out of reach of a delete, in any role: the A2A agent's own store of the conversation, the model provider that saw it, backups until they expire, and in a build that hosts an agent in-process the agent's journal rows for the context |
