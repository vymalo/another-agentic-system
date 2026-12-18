# Tool servers

[Index](../reference.md).

The deployment's tool servers and the person's own.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listToolServers` | query | Lists the tool servers the deployment offers. | none | `ToolServer[]` |
| `listUserToolServers` | query | Lists the person's own tool servers. | none | `UserToolServers` |
| `createUserToolServer` | mutation | Adds a tool server of the person's own. | `body`: `CreateUserToolServerRequest` | `UserToolServer` |
| `updateUserToolServer` | mutation | Changes one of the person's tool servers. | `serverId`: `String`, `body`: `UpdateUserToolServerRequest` | `UserToolServer` |
| `deleteUserToolServer` | mutation | Removes one of the person's tool servers, if it is still at the revision the client read. | `serverId`: `String`, `revision?`: `String` | `NoContent` (`{}`) |
| `authorizeUserToolServer` | mutation | Returns the URL where the person signs in to one of their tool servers. | `serverId`: `String` | `UserToolAuthorization` |
