# Every key: default role and signing clients

| Key | Type, default | Meaning |
|---|---|---|
| `auth.defaultRole` | a role of `auth.roles`, or `null` for none. Absent: `user` when `auth.roles` is absent, `null` when given | the one key where `null` is a value |
| `auth.signingClients` | clients of the issuer (the token's `azp`, or `client_id`) whose prompts must carry the `Prompt-User-Signature` envelope ([ADR 0087](../../../architecture/09-architecture-decisions.md)): at most 64, each 1 to 256 printable characters with no space, none twice, none `auth.browser.clientId`; absent or `[]`: none | needs `server.publicOrigin` when it lists a client |

**Several roles** are unioned, each judged alone. A person with `thread.read` in one role and `agent.invoke` for `coder` in another has both. They may invoke `coder` and no other agent. A role's `agents` limit only the agent permissions that role holds.

**Rules** (exit 78): `auth.defaultRole` is one of the roles. A role name has no space around it. A `scope` or `agents` its role would ignore is an error. `scope: any` is an error naming the ADR: `auth.roles.<role>.scope: any is refused: reading or acting on another person's thread is not a permission (ADR 0039); share the thread instead`. The split form uses `.scope.read` and `.scope.write`. A `role` of the MCP tokens file that `auth.roles` does not define is exit 78, since a typo would hand the token the default role.
