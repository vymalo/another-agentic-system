# Permissions: sharing, deleting, files

| Permission | What it lets the person do |
|---|---|
| `thread.share` | Share one's own thread by a link, widen or narrow it, make a new link ([`sharing`](../data/sharing.md), [ADR 0040](../../../architecture/09-architecture-decisions.md)). No scope. **Taking a link down is not gated by it**: a role that loses `thread.share` never leaves a link up its owner cannot remove. Moot while `sharing.mode` is `disabled` |
| `thread.delete` | Delete one's own thread, which **erases** it: the thread and the threads made from it by an edit, with log, files and links; forks are kept ([ADR 0043](../../../architecture/09-architecture-decisions.md)). No scope, and **no need for `thread.write`**. A deployment that lists its roles does not get it by itself (the built-in `user` and `admin` have it); without it a person is refused 403 `forbidden` whatever the id. A deployment can withhold it on purpose (a legal hold), and then **the operator erases those people's data** in the database and artifact store. Out of reach of any delete: the A2A agent's own store, the model provider, backups until they expire, and an in-process agent's journal rows |
| `artifact.read` | Download the files of one's own threads (`thread.read` alone does not give files) |
