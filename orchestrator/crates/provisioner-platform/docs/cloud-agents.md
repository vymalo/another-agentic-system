# A person's own cloud agents (ADR 0131)

The same provisioner implements the [`CloudAgents`](../../ports/src/cloud_agents.rs) port: a person makes, lists and deletes folder agents named `k-<owner>-<suffix>` through the owner routes. `AgentKind::Folder` is the kind of their form.

**Create** is `PUT /v1/owners/{owner}/agents/{id}` with `If-None-Match: *`.

- The body starts from `with_form(AgentKind::Folder, ..)` (the `cloudAgents.forms.folder` defaults), with `name`, `owner`, `account`, `suspend: false`, `title` and `description` merged in.
- `model` is the form's model id. It is looked up in `with_cloud_agent_models` for the platform's endpoint and alias. Both merge into the form's own `model` mapping, and its other keys (such as `auth: injector`) stay.
- `tags` holds one `tool-<id>` per tool server, which a list reads back.
- `agent.files["skills/<name>/SKILL.md"]` holds each skill (frontmatter, then the text), its files beside it. A skill adds no tag or tool. A skill name or path that is not plain, or a path the form already holds, is `Invalid`. `agent.files["instructions.md"]` holds a frontmatter block (the agent's id as `name`, the form's `description`), then the instructions: adam stops at start on a folder whose agent has no name or no description. A frontmatter block in the person's instructions stays text.
- **It never sends `audience`**, even if the defaults carry one: the platform would list the agent to administrators alone.
- `Owner-Agent-Limit: n` only when the port passes a limit. A `409 owner-limit` is `CloudAgentsError::Limit` with the platform's `limit` and `agentCount`; `already-exists` is `Exists`.
- A model the deployment does not offer, a coder, or another owner's id is `Invalid` before any request.

List and delete: [list and delete](cloud-agents-list.md).
