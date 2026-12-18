# Missions (v1): the plan

Part of [Missions (v1)](../missions-v1.md). A plan is **data**, read strictly: an unknown field is `422`. At most **16 tasks**.

```json
{"version": 1,
 "tasks": [{
   "id": "t1",
   "title": "Add the export route",
   "brief": "What to do, at most 4 KiB.",
   "repository": "app",
   "depends_on": [],
   "writer": "coder",
   "verifier": "reviewer",
   "weight": 3,
   "checks": ["cargo test -p export passes"]
 }]}
```

A task is `queued`, `ready`, `working`, `verifying`, `accepted`, `merged`, `needs_person`, `blocked` or `canceled`. It also has `thread` (its child thread), `branch`, `sha`, `attempts` (at most 2), `reserved` and `spent`.

The core refuses a plan with `422`, naming the field, when it has:

- a cycle or an unknown dependency;
- an agent outside the team, or one the person may not use;
- a verifier that is the task's writer;
- more than 16 tasks, or a `weight` outside 1 to 10.
