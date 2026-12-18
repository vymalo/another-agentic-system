# A2A extension: access tier (v1): 7. The orchestrator, part 9

Part 9 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

`auth.roles.<role>.maxTier` is one of the four. Absent: no cap, so the built-in `user` and `admin` can pick any tier the agent honours. The cap of a person for an agent is the highest cap of **the roles that let them invoke that agent**. It is none when one of those has none ([`config.md`](../config/roles-and-permissions.md#roles-and-permissions) unions roles the same way). A role that cannot invoke the agent neither lifts nor sets it. `maxTier` on a role that holds no `agent.invoke` is refused at startup, as `scope` and `agents` are: it would do nothing. A value outside the four is exit 78, naming the key. It is not a permission: it is a ceiling, so it is not in the `permissions` list. `GET /api/me` gains `maxTier`, a hint for the screen and never a check. It is over the roles that let the person invoke any agent, and absent when there is no cap ([`chat.cstack`](../../../orchestrator/schema/chat.cstack)). A person's roles may differ by agent. Then it can be higher than their cap for one agent, so **the web does not draw its chip from it**.

Next: [part 10](7-the-orchestrator-10.md).
