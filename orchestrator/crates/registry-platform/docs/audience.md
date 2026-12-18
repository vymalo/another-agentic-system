# Agents and audience

Agents are `AgentEndpoint::a2a(service id, card URL, agent token)` with origin `AgentSource::Registry`, the title as name, the tags as given and the item's audience. `agent_token` (`AGENT_REGISTRY_AGENT_TOKEN`) is one deployment-wide bearer sent to every listed agent, until authentication to agents is decided (open question 11).

## The audience says who may use the agent (ADR 0045)

It is read, never guessed, into an [`AgentAudience`](../../ports/README.md):

| Item's `audience` | Result |
|---|---|
| `["*"]` | `Everyone` |
| an array of valid texts | `Roles` (the set of its values) |
| anything else: no member, `[]`, not an array, a non-text element, a text outside the grammar (1 to 64 bytes, each `0x21` to `0x7E`), over 32 distinct values, `"*"` beside another | none: `AdminsOnly`, shown to administrators only |

- The grammar is `AgentAudience::from_values` in `orch-ports`; this crate reads the JSON.
- An audience never removes an agent or skips an item: whether a person sees it is the application's to say, with their roles. Administrators pass an audience they are not named in, and roles come from the roles-claim reader; both differ from the contract's text on purpose.
- A malformed audience is logged at `warn` (service ids, once per change): the agent vanishes for all but administrators. A missing one and `[]` are not reported.

## A person's own cloud agent (ADR 0131, amendment 12)

An item whose service id is a cloud agent id (`k-<owner>-<suffix>`) gets `AgentAudience::Owner(<owner>)`. The item's own `audience` is ignored and not reported.
