# A2A extension: UI catalog (v1): A surface sent again (1 of 8)

[All parts](../a-surface-sent-again.md)

## 1. The catalog (continued)

#### A surface sent again

An agent's plan is one surface that it sends again each time the plan changes. These rules say what that is, in the order they apply.

1. **The same `surfaceId` is the same surface** (A2UI). In one run, the orchestrator sends the whole surface each time as an
   `ACTIVITY_SNAPSHOT` with `replace: true`, and the client replaces the part where it stands ([`agui.md`](../../agui/a2ui-generative-ui/the-envelope-check-2.md#surfaces-in-the-projection)).
