# Schedules (v1): the credential of a firing

Part of [A person's schedules (v1)](../schedules-v1.md); firing itself is on [its page](when-it-fires.md).

A firing has none of its own; it reads the one the schedule was made with.

- **`person`:** follows the person. The ceiling is the roles it was made with. A firing gets the roles of that ceiling the person holds **now**, from their last call with their own credential. That is never more than at creation and never more than today. A schedule lacking `thread.write` or `agent.invoke` stops (`permission_lost`). A person not seen within `auth.followRoles.maxAgeHours` holds their schedules, which fire once, late, after a sign-in. With no `auth.jwt.rolesClaim`, the ceiling alone applies.
- **`api_key`:** keeps the key's id and no roles. **Each firing reads the key again**: roles (kept, or the maker's current ones for a following key), scopes and expiry. A schedule is never wider than its key in permissions or time. A revoked or expired key stops it.
