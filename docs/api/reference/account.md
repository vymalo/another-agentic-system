# Account

[Index](../reference.md). The person's identity, usage and own account.

## The person

Who is signed in, their usage and the public configuration.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `getMe` | query | Reads the signed-in person: identity, roles, permissions and agents. | none | `Me` |
| `getMyUsage` | query | Reads the person's usage for a month. | `month?`: `String` | `MyUsage` |
| `getMyUsageBreakdown` | query | Reads the person's usage for a month cut by day, kind, conversation or agent. | `month?`: `String`, `by`: `String`, `limit?`: `Int` | `MyUsageBreakdown` |
| `getConfig` | query | Reads the deployment's configuration that a client needs. | none | `PublicConfig` |

## Account

Erasing a person's own account. Only counts are kept, without a name, for a set time.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `deleteAccount` | mutation | Erases the person's own account after a confirmation, and keeps only counts, for a set time. | `account`: `String`, `confirm`: `String` | `AccountErased` |
