# Cloud agents

Procedures; handlers unmounted; every answer `no-store`; bodies read without serde's messages.

## Cloud agents (ADR 0131): `src/cloud_agents.rs`, `tests/cloud_agents.rs`

`listMyCloudAgents`, `getCloudAgentOffer`, `createCloudAgent`, `updateCloudAgent`, `deleteCloudAgent`. Create, update and delete run in their own task. An agent always carries `toolBindings` and each skill's `files`, empty ones too: the installed apps can't read a list without them. `AppError::CloudAgent`:

- 404 `cloud_agents_off`, `cloud_agent_not_found`.
- 422 `cloud_agent_invalid` with `field` and `rule` (`empty`, `too_long`, `control_character`, `line_break`, `not_offered`, `too_many`, `format`, `duplicate`, `frontmatter`). `frontmatter`: the instructions or a skill's text open a `---` block. A skill's field is `skills[<index>].name`, `.description`, `.text` or `.files[<path>]`. A body may hold twice the offer's `maxTotalBytes` of skills; the offer answers `skills: {maxSkills, maxSkillBytes, maxTotalBytes}`.
- 409 `cloud_agent_limit` (`limit`, `inUse`) or `cloud_agent_busy`.
- 503 with `Retry-After` when the platform is down; 500 otherwise.

Handlers pass no tier stamp yet, so a deployment with `cloudAgents.limit` gives everybody the `unknown` limit.

**Sharing** (amendment 13): `src/cloud_agent_sharing.rs`. `getCloudAgentAccess`, `listSharedCloudAgents`, `acceptCloudAgentInvitation`, `listCloudAgentInvitations`, `createCloudAgentInvitation`, `revokeCloudAgentInvitation`. 404 `cloud_agent_invitation_not_found`, 409 `cloud_agent_invitation_limit`. No code and no label is logged. [Contract](../../../../docs/api/shared-cloud-agents-v1.md).

Memory and answer reports: [memory and reports](memory-reports.md).
