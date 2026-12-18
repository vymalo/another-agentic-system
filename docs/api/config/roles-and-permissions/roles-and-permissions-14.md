# The orchestrator's configuration file: Roles and permissions (14 of 18)

[All parts](../roles-and-permissions.md)

- **What a person gets** when a request is not theirs to make: **404** for a thread that is not theirs, whatever their roles
  (the answer for one that does not exist, so existence never leaks), **403
  `forbidden`** for a permission their roles lack (the same for every id, so it says nothing of what exists) and for an
  agent their roles do not name, **403 `no_access`** when their roles grant nothing.
