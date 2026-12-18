# Limit profiles

[Index](../reference.md).

An operator gives a person a named profile of the `limits` section. Off unless the deployment sets `limits`; see [the limits](../limits.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `assignProfile` | mutation | An operator gives a person a named profile of the limits. | `body`: `AssignProfileRequest` | `NoContent` (`{}`) |
| `unassignProfile` | mutation | An operator takes the profile of a person away. | `body`: `UnassignProfileRequest` | `NoContent` (`{}`) |
| `listProfileAssignments` | query | An operator lists the profiles and who has one. | none | `ProfileAssignments` |
