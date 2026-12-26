# Shared projects: refusals

Part of [Shared projects (v1)](../shared-projects-v1.md).

| Status | Code | When |
|---|---|---|
| 403 | `forbidden` | the caller is in the project, and their role may not do this; the run, a hand-off or a checkpoint is another person's to answer; an API key |
| 404 | `projects_off` | the deployment has no projects; `getProjectUsage` without `projects.gateway` |
| 404 | `project_not_found` | no such project, or the caller is not in it; a chat of it they cannot read |
| 404 | `project_person_not_found`, `project_agent_not_found`, `proposal_not_found` | nothing of that id in the project |
| 404 | `project_invitation_not_found` | the code is unknown, expired, revoked or taken; no such invitation |
| 404 | `project_pledge_missing` | `getProjectPledge` before the first pledge |
| 404 | `project_offer_not_found` | nothing is offered to the caller |
| 409 | `project_pledge_missing` | an invitation before the first pledge |
| 409 | `project_limit`, `project_people_limit`, `project_agent_limit` | 20 projects of one owner, 100 projects of one person, 50 people and open invitations, 50 agents and teams |
| 409 | `project_agent_not_shareable` | the agent acts with its maker's own accounts or model key, or a member of the team is another person's agent |
| 409 | `project_busy` | `deleteProject` while a chat of the project works. Ask again: from then on nobody starts one |
| 409 | `project_paused` | an answer to a tool call, a card or a hand-off while the project is paused. A message waits instead |
| 409 | `too_many_waiting` | `runAgent` while 20 messages of the chat wait, or 256 KiB of them (text, data and mentions) |
| 409 | `stale_revision` | the pledge's revision is not higher than the one kept |
| 409 | `proposal_closed` | the proposal is already sent or closed |
| 422 | `member_agent_refused` | the caller may not use an agent of the team |
| 422 | `project_invalid` | a name, a text or a label is empty, too long or holds a control character; a month that is not `YYYY-MM` from 1970; a thread with nothing to copy, or an `until` that is no message of it |
| 422 | `bad_statement` | the pledge is not one of this owner for this project, or the model gateway refuses it |
| 503 | `project_payer_unavailable` | `getProjectUsage`: the model gateway, which counts a project's work, did not answer. Try again |

A message to a paused project is not refused: it waits, and the thread says why.
