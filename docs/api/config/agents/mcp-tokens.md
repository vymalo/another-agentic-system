# The users of the MCP tokens file

In `mcp.tokensFile`, **`user` is the person the jobs belong to** (ANR-1163, [ADR 0108](../../../architecture/09-architecture-decisions.md)). It is the id the token gives under `auth.jwt.userClaim`, as `UserId::new` makes it (trimmed, lower-cased). So a job started over `/mcp` belongs to the same person as one started by their sign-in. By claim:

- **`email`** (and any mode that also reads an identity header): an e-mail address, so it has an `@`.
- **`sub`**: the identity provider's `sub`, 1 to 128 of `[A-Za-z0-9._:/-]`, **no `@`**, so the job can be leased and metered.
- **any other claim** (`preferred_username`, `oid`, `upn`...): whatever it holds, `@` or not. Not blank, no control character, at most 256 bytes after trimming and lower-casing.

A user the rule refuses is exit 78 at load, the error naming `mcp.tokensFile` and the entry's position (the first is 1), never the user. A `tokenEnv` not shaped like `[A-Z_][A-Z0-9_]*` is refused unshown, so a token pasted in the wrong field is never printed. A numeric claim value (an employee id) is quoted in YAML (`user: "1042"`).

The file is read once at start. **Rollout:** a `sub` deployment must write subs in its tokens file or exit 78 at start. A deployment on another claim must write what that claim yields. An e-mail user stays valid only when the claim yields one. A user that does not match is not refused but names nobody who signs in, so its jobs are not in their thread list. Check the file's users against the claim before the roll out.
