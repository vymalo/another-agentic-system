# Projects (v1): The fields of a project, part 13

Part 13 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

3. **The access tier** of a message:
   - the **ceiling** is the lowest of the role's cap (`maxTier`, [`access-tier-v1.md`](../access-tier-v1.md)) and `tier.ceiling`; absent means no cap;
   - a message that **names a tier** above the role's cap is refused as before; **then** one above `tier.ceiling` is **422 `tier_above_project`**
     (the role's error wins when both apply);
   - a message that **names none** is sent under `tier.default` lowered to the ceiling; with no `tier.default` and a ceiling, under the ceiling; with
     neither, as [ADR 0061](../../architecture/09-architecture-decisions.md) says today (nothing named for a
     person with no cap). The agent's live card still decides what it honours.
4. **The agent:** the agent the message or a mention names, else the project's `defaultAgent`, else the deployment's default agent.

Next: [The chat and its project](the-fields-of-a-project-14.md).
