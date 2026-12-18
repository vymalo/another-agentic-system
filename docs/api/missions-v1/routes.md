# Missions (v1): routes and errors

Part of [Missions (v1)](../missions-v1.md).

| Route | What it does | Answers |
|---|---|---|
| `POST /api/missions` | Draft from `{goal, limit, repositories, team, done}` | `201` state `drafted`; `422` with the field; `409 mission_limit` past `missions.max_per_person` |
| `GET /api/missions` | The person's missions, newest first; `?state=`, `?cursor=` | `200 {missions, next}` |
| `GET /api/missions/{id}` | One mission with plan and tasks | `200`; `404` |
| `PATCH /api/missions/{id}` | Change `goal`, `limit`, `repositories`, `done` while `drafted`; `limit` while `waiting` or `paused` | `200`; `409 invalid_transition`; `428` without `If-Match` |
| `GET .../{id}/plan` | The proposed or approved plan | `200 {version, status, plan}`; `status` is `proposed` or `approved` |
| `POST .../{id}/plan/approve` | Approve, optionally edited: `{version, plan?}` | `200`; `409 plan_stale` if `version` is not the proposed one; `422` |
| `POST .../{id}/plan/reject` | Send back to the lead with a note | `200`; the lead proposes again |
| `POST .../{id}/start` | `planned` to `running`, after the limit check | `200`; `429` naming the limit and its value |
| `POST .../{id}/pause`, `/resume`, `/stop` | Pause, resume, stop for good | `200`; `409 invalid_transition` |
| `POST .../{id}/tasks/{task}/retry`, `/skip` | The person's answer to a task that failed twice | `200`; `409` if not `needs_person` |
| `GET .../{id}/events` | Events after `?after=` | `200 {events, next}` |

Write rules: [what a mission may do](rules.md#writes).
