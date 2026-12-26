# Cloud agents

[Index](../reference.md). A person's own cloud agents. Off unless the deployment sets `cloudAgents`. [The rules](../config/platform/cloud-agents.md). More: [a person's own skills](cloud-agents-skills.md).

A person's own cloud agents. Off unless the deployment sets `cloudAgents`. A form carries up to 1000 skills. Each has a `name`, a `description` and a `text`. The offer says the limits, and [the configuration page](../config/platform/cloud-agents.md) says the rules.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyCloudAgents` | query | Lists the person's cloud agents, each with its skills and their text. | none | `CloudAgent[]` |
| `getCloudAgentOffer` | query | Says what a cloud agent's form may name, and the limits of its skills. | none | `CloudAgentOffer` |
| `createCloudAgent` | mutation | Makes a cloud agent with its skills and role; it starts at once. | `body`: `CloudAgentForm` | `CloudAgent` |
| `updateCloudAgent` | mutation | Changes a cloud agent or its role, and replaces its skills; it keeps its id. | `id`: `String`, `body`: `CloudAgentForm` | `CloudAgent` |
| `deleteCloudAgent` | mutation | Deletes a cloud agent. | `id`: `String` | `NoContent` (`{}`) |
| `listSkillMarketplace` | query | Lists the skills catalogue, by id, with a query and pages. | `query?`: `String`, `limit?`: `Int`, `offset?`: `Int` | `SkillMarketplaceList` |
| `getSkillMarketplaceItem` | query | Reads one catalogue skill, in the shape a form's skills take. | `id`: `String` | `CloudAgentSkill` |
