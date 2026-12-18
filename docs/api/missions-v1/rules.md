# Missions (v1): what a mission may do

Part of [Missions (v1)](../missions-v1.md).

## Access

The chat API's bearer and roles apply. Only the owner sees a mission: anyone else, an administrator included, gets **404**, and `?owner=` is **400**. `missions.enabled` off makes every route **404**.

## What it may do

- **Build in its own repositories**, at the access and network tier of the message that started it, and nothing else. More is a form question to the person and the mission is `waiting`. No text an agent or page wrote grants it.
- **Spend** only its reservations: each task has a share of `limit.tokens`, recorded before dispatch. The lead's share is 10 % and verification 15 % (proposed). A task over its share is parked, never killed. A mission over its limit is stopped.
- **Be accepted** only by a verifier that is not the task's writer, on the pushed SHA, in its own context. `done` needs every check to pass on the same integration tip.


## Writes

A write needs `If-Match` with the mission's revision; a stale one is `412`. An idempotency-key header on `POST` makes a retry safe. A mission thread refuses a fork (`409 mission_not_forkable`) until the mission is terminal.

## Errors

Problem details as in [`chat.cstack`](../../../orchestrator/schema/chat.cstack), with a `code`: `invalid_transition`, `plan_stale`, `plan_invalid` (with `field`), `mission_limit`, `mission_depth`, `mission_not_forkable`, `limit_exceeded` (the limit's name and value), `agent_not_allowed`. No error holds the goal, a brief or a token.
