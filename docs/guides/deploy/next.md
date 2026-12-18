# 7. Next

Part of [Deploy to a cluster](../deploy.md).

Nothing here backs up the database: [backups](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#backups) are off by default. Also off or left out: [several coders](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#several-coders-one-per-github-owner), [web search](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#web-search-and-context7), [sharing](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#sharing-a-thread), [more database instances](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#scaling-the-database-issue-290). Why it has this shape: ADR 0041. What has not run on a cluster: [the chart's list](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#unverified).

## Trusting the edge's stamp

The orchestrator reads a token only (`auth.mode: jwt`). It can instead trust the identity the platform's edge stamps. Turn the chart's own edge off and set `auth.mode`, `auth.defaultRole` and `orchestrator.agentListener.enabled` ([the stamp](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-edges-identity-stamp-adr-0119), [the agents' listener](../../api/config/the-internal-listener-the-run-routes.md#the-agents-listener)).

A stamp is a header, so only the edge's pods may reach the API port. The NetworkPolicy does that: list only the edge's pods in `networkPolicy.callers` and the agents' pods in `networkPolicy.agentCallers`. The agents then call their own port, which reads no stamp.
