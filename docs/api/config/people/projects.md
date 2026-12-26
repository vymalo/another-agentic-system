# Every key: projects

[Shared projects](../../shared-projects-v1.md): several people share chats, agents and one owner's pledge.

**Absent is off**: every procedure of a project answers 404 `projects_off`. The section has no key today, so `projects: {}` turns projects on. An unknown key is exit 78.

Do not write it in production yet. Nothing counts a project's work for its owner yet. The [limits](../../limits.md) of a role count each project on its own, so a person has them again in every project they are in.

Turn it on once every replica runs this version, and do not go back to an older one after. An older replica cannot read a chat of a project and loses what waits in it.

Turning it off again keeps the rows. An account erase clears a person from them either way.

```yaml
projects: {}
```
