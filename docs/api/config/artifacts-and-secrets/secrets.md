# Every key: secrets

Where the credentials of the MCP servers **people add themselves** are kept ([ADR 0046](../../../architecture/09-architecture-decisions.md): a token, a key, the pending state of an authorization). By default (`store: pg`) they are sealed with AES-256-GCM in a table of the orchestrator's own Postgres ([`orch-secrets-pg`](../../../../orchestrator/crates/secrets-pg/README.md)) under a key kept here **by reference**. Or (`store: openbao`) in a KV v2 mount of OpenBao, which seals them. **Absent: no store.** Every role reads and checks the section. It is **used only when [`userToolServers.enabled`](../tools/user-tool-servers.md) is true**. Then the roles that serve routes (`all`, `control-plane`) build the credential broker and sealed store. With it off, or in a `worker`, nothing is opened or migrated. Routes reach the store only through the broker. `orchestrator secrets rewrap` uses it too.

| Key | Type, default |
|---|---|
| `secrets` | the store of a person's own credentials. Absent: none. Present: `store` is required |
| `secrets.store` | `pg` \| `openbao`; required. Names only what this build compiled in (`secrets-pg`, `secrets-openbao`, both on by default), else exit 78 naming it. The chosen store's section is required, the other's refused |
