# A person's tools on their computer

[Index](../reference.md). For an agent that runs on the person's own computer.

For an agent that runs there: the credentials stay with the orchestrator.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `offerUserTools` | query | Lists the tools of all the person's tool servers that are ready. | none | `OfferedUserTools` |
| `callUserTool` | mutation | Calls one of them, and answers its text. | `body`: `CallUserToolRequest` | `UserToolResult` |
| `prepareUserTools` | mutation | Reads what the person's tool servers offer while they write, and waits for none of them. | none | `NoContent` (`{}`) |
