# Thread history pages

- **Status:** **built** ([ADR 0059](../architecture/09-architecture-decisions.md) option C). The operations `getThreadHistory`, `getSharedThreadHistory` and `getPublicSharedThreadHistory` are in [`chat.cstack`](../../orchestrator/schema/chat.cstack). This page keeps the **rules**.
- **Defined by:** the orchestrator (`agui-projection/src/history.rs` is the fold, `surface-agui/src/history.rs` the routes). **Used by:** the web, desktop and mobile apps.
- **Not an A2A extension.** It is a second, finite read of the [AG-UI projection](agui/connect-binding/connect-binding.md#connect-binding). A client uses it to get the end of a long thread first, or the settled runs after a point it holds.

## Purpose

`connectThread` replays a thread from its first event. A history page is the same frames for **a few chains of settled runs**, in one JSON document, with the small facts about everything before it that the screen needs at once. The stream stays the way to follow a thread.

## Parts

- [Routes](history/routes.md): who reads what.
- [Chains, turns and pages](history/chains.md).
- [Request](history/request.md) and [response](history/response.md).
- [Rules, errors, configuration](history/rules.md) and [tests](history/tests-the-contract-has.md).
