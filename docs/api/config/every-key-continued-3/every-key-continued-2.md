# The orchestrator's configuration file: Every key (continued) (2 of 10)

[All parts](../every-key-continued-3.md)

- **Rules** (exit 78, each naming its key): a `maxTier` that is not one of the four tiers, or on a role that does not hold `agent.invoke` (`auth.roles.<role>.maxTier`);
  `auth.defaultRole` is one of the roles; a role name has no space around
  it; no permission is listed twice; a `scope` or `agents` that its role would ignore is an error, `scope: any` is an error naming
  the ADR (`auth.roles.<role>.scope: any is refused: reading or acting on another person's thread is not a permission (ADR 0039); share the thread instead`;
  `.scope.read` and `.scope.write` for the split form), and so is an empty
  `agents`; `auth.roles: {}` is an error (leave the key out for the built-ins). An agent id that no agent has matches
  nothing (the roles are read before the agents are). A `role` of the MCP tokens file that `auth.roles` does not define
  is exit 78 too: a typo would otherwise hand the token the default role.
