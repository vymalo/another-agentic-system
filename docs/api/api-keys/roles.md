# The roles of an API key

Part of [API keys](../api-keys.md).

`createApiKey` takes `roles`, chosen by the person in the client's card; the agent's hints never carry it.

| `roles` | The key acts with |
|---|---|
| `snapshot` (the default) | the roles the maker had when the key was made, kept with the key |
| `follow` | the maker's **current** roles, read at each use |

`createApiKey` and `listMyApiKeys` say the mode in `rolesMode`. Any other `roles` is a 400.

A scope must still be a permission the maker holds when the key is made. In both modes the key is cut to its scopes on every call. A `follow` key holds no scope the maker's current roles no longer grant.

**How a `follow` key reads the roles.** Each request the maker makes with their **own** credential records the roles it carried, at most hourly unless the set changed. A request made with a key, or with a credential carrying no roles, never records. A `follow` key reads the last set recorded, so a role removed at the identity provider is gone at the maker's next request.

**How old is too old.** `auth.followRoles.maxAgeHours` (default 168, from 1 to 720) is how old the record may be. A `follow` key used when the record is older, or when there is none, is refused with the same 401 as a revoked key. It works again once the maker makes a request. `listMyApiKeys` answers the limit as `followRolesMaxAgeHours` (absent where no roles are kept).

**Where it is off.** A deployment with no `auth.jwt.rolesClaim` cannot know roles. There `createApiKey` with `follow` answers 422 `follow_roles_unavailable`, and `snapshot` works as before.
