---
sidebarTitle: Agents with no row
---

# Look at a cloud agent with no row

The platform can hold a [cloud agent](../../api/config/platform/cloud-agents.md) that no row here names. It costs money and can hold a person's data. The orchestrator **only reports** it. It never deletes, stops or changes one.

## The report

With `cloudAgents` set, the `worker` and `all` roles check once an hour.

- The metric is `cloud_agents_without_row`. Aggregate replicas with `max`.
- The log line says `cloud agents exist on the platform with no row here`, with at most 100 ids.

An agent counts after two complete checks, 30 minutes or more apart. So the first figure comes about an hour after a start. **No sample means unknown**, not zero. A warning says which check failed.

The check asks only for people with a row or a thread. It misses agents of erased accounts and earlier user ids. It also misses an agent whose configuration the platform cannot read.

## Before you remove one by hand

A missing row does not show that nobody needs the agent. Check each id (`k-<owner>-<6 characters>`):

1. No row: `SELECT 1 FROM cloud_agents WHERE id = '<id>';` returns nothing.
2. No second orchestrator uses this platform with the same sign-in provider. Its agents look the same.
3. This database was not restored from a backup older than the agent.
4. Nobody made it by hand. In the Platform API, read `GET /v1/agents/<id>` and `managedBy`.
5. You may erase its data. Deleting the agent deletes what it stored.

Then delete it as the platform's operator. The platform, not this service, holds that right.
