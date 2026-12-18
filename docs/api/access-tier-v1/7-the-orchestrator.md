# A2A extension: access tier (v1): 7. The orchestrator

This page is part of [A2A extension: access tier (v1)](../access-tier-v1.md).

## 7. The orchestrator

The web sends the choice on the run that carries the message, like the mentions:
`forwardedProps["vymalo.tier"] = "plan"` ([`agui.md`](../agui/reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)). `null` or no member: no choice, nothing is
written or activated. Before **anything** is written the orchestrator checks:

| Check | Refused as |
|---|---|
| The member is a string, one of the four | **400** |
| The person's roles allow the tier ([section 8](#8-roles-and-the-web)) | **422** "the tier 'bypass' is above what your role allows" |
| The thread's agent: its live card lists the extension and its `tiers` contain it | **422** "this agent does not take the tier 'plan'" |
| The card cannot be read | **503**, retryable; nothing is written |

A tier is **never silently dropped**. The web only offers what the card honours, so the second refusal happens through the API,
or when a card changed between the list and the send. Ignoring the choice would run the agent under its default, perhaps `auto`,
for a person who asked for `plan`. A run that has no message to put it on (a cancel, an attach) is checked for its
shape (400) and the member is ignored with a warning; an A2UI action names no tier and continues the job's.

**A message that names none.** One place decides what a message is sent under (`App::resolve_tier`), for a first message, a
follow-up, a fork's first message, an edit and an action:

| The message names none, and | It is sent under |
|---|---|
| the person's roles hold no cap for this agent, and it continues nothing | **none**: no card is read, and the request is the plain A2A request it always was |
| a cap holds for this agent, and the live card lists the extension | the highest tier `t` in the card's `tiers` with `t <= min(default, cap)`. It is sent, activates the extension and is logged on the message, so the job's tier is pinned and every later message that names none (and every rework) keeps to it. **422** "this agent has no access tier at or below 'edits', the most your role allows" when no tier qualifies |
| a cap holds, and the card does not list the extension | **no tier, and the cap is pinned**: the plain message is sent while the card lists no tier, because the cap cannot be said to an agent that has none. The cap is logged (`tierCap`) and kept on the job and the rows, and the dispatcher decides again from the live card each time it sends (see below) |
| a cap holds, and the card lists the extension with parameters that cannot be read | **422** "the agent lists access-tier/v1 with parameters that cannot be read, so the tier your role allows ('edits' at most) cannot be given to it" (fail closed: an agent that says it has tiers and cannot say which is not run above the cap by guessing); nothing is written |
| a cap holds, and the card cannot be read | **503**, retryable; nothing is written |
| it continues a job (an answer, an MCP message to an unfinished job, an action) or replaces a message (an edit) | the tier it continues, lowered to the cap and rounded down to the highest tier the card still honours ([section 6](5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents)) |

This closes the gap the first version had: a role capped at `edits` that left the chip alone (or came in over MCP) was run at the
agent's own `auto`, above its cap.

A tier that passes is stored **as sent** in the `user_message` event (`tier`, omitted when none), so an export shows it, and
projected as `TEXT_MESSAGE_START.metadata["vymalo.tier"]` so a reload and another tab show it. It is the tier the message was sent
under: the one named, the one decided for a message that named none, or the one inherited. A fork's first message and a message
sent while the agent works carry their own. The body of `POST /api/threads/{id}/fork` has `tier` for the first message and for an
edit, checked as a run's is (an edit that names none keeps the replaced message's).

**At the send**, the dispatcher reads the card again (`App::tier_for_send`), for a delegation, a steer, the delegation of an action,
a rework and an ask. If the row has a tier and the card still honours it, the message is activated and sent as in
[section 4](../access-tier-v1.md#4-the-message). If the card cannot be read, the row is retried by the dispatcher's backoff. If it is read and no longer
honours the tier, the job **fails** with "the agent no longer takes the access tier 'plan'" and nothing is sent. The orchestrator
never sends the message without its tier. It never falls back to the default, the rule of
[ADR 0008](../../architecture/09-architecture-decisions.md).

If the row has **no tier but a cap**, the card decides the tier: a card that lists none gets the plain message; one that lists tiers
gets the highest within `min(default, cap)`; one that has none that low, or lists the extension badly, fails the job (classified
`unsupported`, a message that says why, nothing sent). A steer that cannot be given a tier is not sent into the task: it becomes the
delegation it stands for, which fails the same way. A row with neither tier nor cap is the plain message and reads no card for a tier.

**Two reads, one decision.** The dispatcher decides from a card it reads, and the adapter reads the card again for the send. A message sent
plain because the first read listed no tier, while the row holds a cap, carries the cap in the request (`SendRequest.tier_cap`): if
the adapter's own read lists the extension by then (the agent was redeployed in between), it sends nothing and answers a retryable
error, and the dispatcher decides again from the card as it now stands. Otherwise the agent would run the message at its own default,
above the cap. The cap is not the tier: it is never sent to the agent.

The orchestrator reads the echo (`tier` in the task's metadata under the URI) and records it on the job's `agent_status` event
(`data.tier`, settled 2026-10-11), so the log holds what was asked and what the agent said. It compares nothing. An agent that lists the
extension and works above its tier has a defect, as in [`steer/v1`](../steer-v1.md#4-refusals): the orchestrator cannot see inside a task.

## 8. Roles and the web

**One optional line caps the highest tier a role may pick:**

```yaml [orchestrator.yaml]
auth:
  roles:
    chat-only: { permissions: [agent.read, agent.invoke, thread.read, thread.write], agents: [chat], maxTier: auto }
```

`auth.roles.<role>.maxTier` is one of the four. Absent: no cap, so the built-in `user` and `admin` can pick any tier the agent
honours. The cap of a person for an agent is the highest cap of **the roles that let them invoke that agent**. It is none when one of
those has none ([`config.md`](../config/roles-and-permissions/every-key-continued.md#roles-and-permissions) unions roles the same way). A role that cannot invoke the agent
neither lifts nor sets it. `maxTier` on a role that holds no `agent.invoke` is refused at startup, as `scope` and `agents` are: it
would do nothing. A value outside the four is exit 78, naming the key. It is not a permission: it is a ceiling, so it is
not in the `permissions` list. `GET /api/me` gains `maxTier`, a hint for the screen and never a check. It is over the roles that let the person invoke any agent, and absent when there is no cap ([`chat.cstack`](../../../orchestrator/schema/chat.cstack)). A person's roles may differ by agent. Then it can be higher than their cap for one agent, so **the web does not draw its chip from it**. The capabilities document of the selected agent carries the cap **for that agent** beside its offer. That is `custom[<uri>] = {tiers, default, maxTier?}`. `maxTier` is the highest tier the person asking may use of this agent. It is absent when no role of theirs caps it. The orchestrator decides. It checks the cap each time it writes a message ([section 6](5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents)). It keeps no default cap: a role without `maxTier` has none (settled 2026-10-11 on the owner's direction, awaiting their confirmation).

**The web** draws a chip beside the tools picker in the composer's toolbar, and only when the selected agent's capabilities
document has `custom[<uri>]`. Hidden otherwise: no disabled control, no placeholder, no fake setting. Its rules:

- It offers the agent's `tiers` up to the person's `maxTier` **for the selected agent** (the member of the capabilities document), each
  with its one-line meaning ([section 3](../access-tier-v1.md#3-the-four-tiers)). A person capped on one agent and not on another sees a chip that
  follows the agent.
- Until the person picks, it shows what the message runs under without a pick, marked as the default, and sends **no** tier. For a
  person with no cap that is the agent's `default`; for one whose cap is lower it is the tier the orchestrator will run the message
  under (the highest within the lower of the default and the cap), so the chip never shows a tier the message does not get.
- Once the person picks, it sends that tier with every message of the thread, and with an edit. A fork continues with the pick of the
  thread it came from. The choice is a per-person convenience kept in the browser. The orchestrator keeps no choice of the thread.
- A remembered tier the agent no longer honours, or the cap no longer allows, is forgotten and the chip says so. While the card
  cannot be read at all (no chip is drawn), the remembered tier is still sent: the orchestrator reads the card, and decides.
- A thread the person may read and not change has no chip, as it has no tools picker.
- A message shows the tier it was sent under: at once for a tier the person picked, and for one the orchestrator decided when the
  page next reads the log.

The chip is built; its screens are the web's own (`pnpm screens`), under [As built](as-built-2026-10-11.md#as-built-2026-10-11).

## 9. Security

- **The tier is a promise, not a boundary.** The orchestrator cannot see inside a task. A deployment that needs a boundary gives
  the agent a credential that cannot do the thing: a read-only token for a `plan`-only agent.
- **A tier only narrows.** It never grants what the deployment withheld: the credential, a GitHub App's granted permissions,
  branch protection and the coder's `CREATE_REPO_OWNERS` apply at every tier.
- **Only the person's message sets it** ([section 4](../access-tier-v1.md#4-the-message), rule 4). The messages the orchestrator sends on the thread's behalf carry the tier of the person's last message and never a higher one ([section 6](5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents)); the MCP surface, webhooks and timers cannot choose one, and a person with a cap who names none is not run above it ([section 7](#7-the-orchestrator)).
- **`bypass` is the person's explicit choice,** per message, and a role can forbid it.
- **The echo is read as one of four words.** Anything else is dropped and counted, and never fails a task.

## Example: adam's coder

The owner's choice of 2026-10-11 for how adam's coder maps its tools onto the tiers. It is an example of an agent's own mapping,
not part of the contract: another agent maps its tools its own way. On renaming and deleting repositories: *"Even renaming or
deleting repos should be allowed, but only via bypass tier."*

| Tier | The coder |
|---|---|
| `plan` | Read-only tools only, and a plan as the answer |
| `edits` | Edit files, commit, push branches, open pull requests. No merge, no repository creation, no rename, no delete. The consent form for a repository the person did not name stays |
| `auto` (adam's default) | Everything in `edits`, plus `merge_pull_request` and `create_repository`. A bare repository name the person writes counts as named, so no form. No rename, no delete |
| `bypass` | Everything in `auto`, plus `rename_repository` and `delete_repository`, and no consent form at all |

GitHub's own branch protection and the App's granted permissions still apply at every tier.

## What the build changes

| Place | Change |
|---|---|
| Orchestrator | the closed `AccessTier` enum, the checks of [section 7](#7-the-orchestrator), the `tier` of `user_message` and of `agent_status`, the adapter that activates the extension, the dispatcher's second read of the card, `maxTier` on a role |
| [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json) | the event member, the inbound row and the projected metadata, `custom[<uri>]` with its params, `Me.maxTier`, `auth.roles.<role>.maxTier` |
| Web | the chip, `Me.maxTier`, the tier on a message |
| adam-rs | [ADR 0061](../../architecture/09-architecture-decisions.md) |
