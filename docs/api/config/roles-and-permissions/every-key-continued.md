# The orchestrator's configuration file: Roles and permissions (1 of 18)

[All parts](../roles-and-permissions.md)

## Every key (continued)

### Roles and permissions

([ADR 0033](../../../architecture/09-architecture-decisions.md), built by S15.)
The roles of a request are the ones its credential carries: the token's `auth.jwt.rolesClaim`, or the `role` of an
MCP token's entry. The proxy header carries none. `auth.roles` says what each role grants; a role it does not name
grants nothing (the names are compared exactly: `Admin` is not `admin`). A person none of whose roles is named gets
`auth.defaultRole`, and a person with nothing at all is refused (403) by every operation but
[`GET /api/me`](../../../../orchestrator/schema/chat.cstack), which says why.

A request a person makes with their own credential also records the roles it carried. This needs `auth.jwt.rolesClaim`. An API key that follows its maker reads that record (see `auth.followRoles.maxAgeHours`). A request made with a key never records.
