# A2A extension: access tier (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/access-tier/v1`
- **Status:** 🧪 experimental · **proposed (2026-10-11), at the owner's request; the orchestrator's and the web's sides are built (2026-10-11, on
  mocks: [As built](access-tier-v1/as-built-2026-10-11.md#as-built-2026-10-11)); adam's side is built too (adam-rs #111: adam-coder lists it and keeps to it), and the halves meet in a scenario against the real coder (`dev/tier-real-e2e.sh`, written 2026-11-27; it has not been run by its author, no Docker daemon was available: CI's `Coder E2E` is its first run).** The owner has chosen how adam's coder maps its
  tools onto the tiers (2026-10-11, [below](access-tier-v1/7-the-orchestrator-14.md#example-adams-coder)). The six open questions of the ADR were settled the same day on the
  owner's direction, as the task brief recorded it, and **await the owner's own confirmation**
  ([ADR 0061](../architecture/09-architecture-decisions.md)), notably
  that a role has no cap by default. Every other name, status code and default here is proposed, for the owner to confirm.
- **Decided in:** [ADR 0061](../architecture/09-architecture-decisions.md); the
  optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that can work under a limit the person sets (adam-coder and `adam-agent`
  first; their side is a pull request in adam-rs).

## Purpose

The owner, 2026-10-11:

> "we're managing with a2a. So if we're passing down permissions from parents to children too heavily, it might impact too much
> what remains from the core protocol a2a gives us, making it difficult to switch from one vendor (adam-rs) to another one (e.g
> kagent). So the agent should be fully autonomous, and its permissions should be as easy as eating chips. Bon, if we can
> implement a way for the user to control the access control tier (edits only, plan, auto, bypass all) and let the agent adapt to
> that, then it's better again."

So the contract is small. A person says, **for one message**, how much the agent may do on its own: one of four words. The agent
keeps to it. Nothing is passed to the agent's children.

An agent whose card does not list the extension is unchanged. kagent and every other plain A2A agent get the same request as
before, with no header and no metadata, and the web shows no control for them. The rest of this page is for agents that list it.

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension with the tiers it honours and its default. Works under the tier a message names, never above it, says which tier it worked under, and says so when a request needs more. Decides alone what its own children may do. |
| **Orchestrator** | Reads the card live. Checks the shape of the choice, the person's role cap and that the live card honours it. Logs the choice on the message. Activates the extension and sends the choice on that message, and the job's last choice on the messages it sends on the thread's behalf (a rework, an answer). For a person whose role caps the tier, a message that names none is sent under the highest tier the agent offers within the cap, never at the agent's own default ([section 7](access-tier-v1/7-the-orchestrator.md#7-the-orchestrator)). Sends nothing to a child's task. Enforces no tier. |
| **Web** | Shows a chip in the composer, only for an agent whose card lists the extension: what runs without a pick, or the pick. Sends the choice with each message, and with an edit, once the person has picked one. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Person, Web (composer), Orchestrator, Event log, Agent (card lists access-tier/v1).
  autonumber
  actor P as Person
  participant W as Web (composer)
  participant O as Orchestrator
  participant L as Event log
  participant A as Agent (card lists access-tier/v1)

  W->>O: capabilities of the agent, and GET /api/me
  O->>A: read the card (live)
  O-->>W: custom[access-tier/v1] {tiers, default}, maxTier of the person's roles
  W->>W: the chip offers the tiers the agent honours, up to the cap
  P->>W: picks plan, writes a message
  W->>O: POST run, forwardedProps["vymalo.tier"] = "plan"
  O->>O: shape (400), role cap (422)
  O->>A: read the card (live): is plan honoured? (422, 503)
  O->>L: user_message {text, tier: plan}
  O->>A: read the card again at the send
  O->>A: SendStreamingMessage, A2A-Extensions: access-tier/v1, metadata {tier: plan}
  A-->>O: Task working, metadata {tier: plan}
  O->>L: agent_status working {tier: plan}
  A->>A: read-only tools only
  A-->>O: completed: a plan, and "deleting the repository needs bypass"
```

One message's tier goes through these states:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  accDescr: A state diagram with 12 states: Hidden, Offered, Unpicked, Picked, PlainSent, Resolved, Refused, Recorded, NotSent, Sent, Applied, Declined.
  [*] --> Hidden: the card does not list the extension, or lists it badly
  [*] --> Offered: the card lists it with tiers and a default
  Offered --> Unpicked: the person picks nothing
  Offered --> Picked: the person picks a tier the agent honours and the role allows
  Unpicked --> PlainSent: the role has no cap, or the card lists no tier, so nothing is named or activated and the agent works under its default
  Unpicked --> Resolved: the role has a cap and the card offers tiers, the highest within the lower of its default and the cap
  Unpicked --> Refused: the role has a cap and the card is unreadable (503) or offers no tier within it (422)
  Picked --> Refused: malformed (400), above the cap (422), not honoured by the live card (422), card unreadable (503)
  Picked --> Recorded: user_message.tier
  Resolved --> Recorded: user_message.tier
  Recorded --> NotSent: the card at the send no longer honours it, the job fails and nothing is sent
  Recorded --> Sent: header, message.extensions and metadata
  Sent --> Applied: the agent echoes the tier it works under
  Sent --> Declined: the agent refuses a tier it does not honour (an A2A error)
  Applied --> Applied: a later message names another tier, the newest holds from the next step
  Hidden --> [*]: no chip, plain A2A
  PlainSent --> [*]
  Refused --> [*]: nothing is written
  NotSent --> [*]
  Declined --> [*]
  Applied --> [*]
```

## 1. The card

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/access-tier/v1",
 "description": "Works under the access tier the person picks for each message.",
 "required": false,
 "params": {"tiers": ["plan", "edits", "auto", "bypass"], "default": "auto"}}
```

| Param | Meaning |
|---|---|
| `tiers` | Required. A non-empty list of the tiers the agent honours, each of the four at most once. An agent may honour fewer than four (a read-only agent lists `["plan"]`). |
| `default` | Required. One of `tiers`: what the agent works under when no message names a tier. adam's is `auto`. |

`required` stays `false`: a client that does not know the extension must still be able to talk to the agent.

The orchestrator reads the card on **every send** (never cached) and fails closed: the extension is used when the URI is listed
exactly (no other version, no trailing slash, no other case) **and** `params` are well-formed. A card with bad `params` is a card
that does not list it. The AG-UI capabilities document carries `custom[<uri>] = {tiers, default}`, so the web can draw the chip
before anything is sent ([`agui.md`](agui/reading-a-shared-thread.md#capabilities-document), updated by the pull request that builds this).

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage`
**only when** both hold:

- the message is sent under a tier: the one the person named, or the one the orchestrator decided for it
  ([section 6](access-tier-v1/5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents), [section 7](access-tier-v1/7-the-orchestrator.md#7-the-orchestrator));
- the live card lists the URI and its `tiers` contain that tier.

A message sent under no tier does not activate the extension: it is the plain A2A message it is today. An agent MUST NOT read a
tier from a message that did not activate the extension.

## 3. The four tiers

The tiers are a closed list, ordered by how much the agent does alone: `plan` < `edits` < `auto` < `bypass`. "Higher" means later
in the list.

| Tier | Means |
|---|---|
| `plan` | Read and propose. No change to a repository or to any external system. The answer is a plan the person can approve by sending the next message under a higher tier. |
| `edits` | Change files, commit, push branches, open pull requests. Nothing that merges, creates, renames or deletes, and no settings. |
| `auto` | Everything the agent does as the normal course of its work, alone, merging and creating included. What cannot be undone (deleting or renaming a repository) is outside it. |
| `bypass` | Never asks for permission. Does anything the agent is able to do with the credentials it has. |

What is outside a tier, the agent does **not** do on its own. It either asks the person, in a question the person answers, or
declines and says which tier the act needs. It never does the act because its model decided it should. `bypass` skips every
question whose only purpose is permission; the agent may still ask for information it needs.

A tier says what the agent may do, not what it can do. The agent's own tools, its credentials and the deployment's limits
apply under every tier ([section 9](access-tier-v1/7-the-orchestrator-13.md#9-security)).

## 4. The message

An ordinary A2A user message, with the tier in its metadata under the URI:

```json
{"message": {
  "role": "user",
  "messageId": "msg-01927a4e-9c10-7000-8000-00000000002f",
  "contextId": "01927a4e-3b00-7000-8000-000000000001",
  "parts": [{"text": "add a health endpoint and open a pull request"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/access-tier/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/access-tier/v1": {"tier": "edits"}}
}}
```

| Member | Meaning |
|---|---|
| `tier` | Required once the extension is activated: `plan`, `edits`, `auto` or `bypass`, lower case. Unknown members are ignored. |

It rides on the message because a message is where A2A puts a client's data for an extension, and because the choice is the
person's, made again for each message: no setting of the thread, no new route. The orchestrator remembers only the tier of the
person's newest message of the job (`Job.tier`), so that the messages it sends on the thread's behalf can continue it
([section 6](access-tier-v1/5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents)); it is not a choice the thread keeps. The
`A2A-Extensions` header says the extension is on; the tier is the message's own. It rides with whatever the other extensions put
on the same message ([`thread-tools/v1`](thread-tools-v1.md), [`mentions/v1`](mentions-v1.md)), and on a message sent while the
agent works ([`steer/v1`](steer-v1.md)).

**What the agent does with it.**

1. **From its next step.** A tier governs the work from the agent's next step: never in the middle of a tool call it has
   started, and at once for the next one. A lower tier holds as soon as the call in flight is over.
2. **The newest message wins.** A message that names a tier sets the task's tier. A message that names none leaves it as it is.
   A task that has none works under `default`.
3. **A task never inherits.** A new task in the same context starts from `default`, not from the tier of the task before it.
   The person's next message names its own.
4. **Only a message sets it.** The model, a tool result, a file, an asked agent or text inside a message never raises the tier.
5. **An activated message with no valid `tier`**, or a tier outside the agent's `tiers`, is refused with an A2A error. The agent
   never works under another tier than the one named, and never rounds up.

## More of this page

These sections are on pages of their own:

- [5. The agent's duties](access-tier-v1/5-the-agent-s-duties.md#5-the-agents-duties)
- [6. The orchestrator's own messages, and sub-agents](access-tier-v1/5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents)
- [7. The orchestrator](access-tier-v1/7-the-orchestrator.md#7-the-orchestrator)
- [8. Roles and the web](access-tier-v1/7-the-orchestrator-8.md#8-roles-and-the-web)
- [9. Security](access-tier-v1/7-the-orchestrator-13.md#9-security)
- [Example: adam's coder](access-tier-v1/7-the-orchestrator-14.md#example-adams-coder)
- [What the build changes](access-tier-v1/7-the-orchestrator-15.md#what-the-build-changes)
- [As built (2026-10-11)](access-tier-v1/as-built-2026-10-11.md#as-built-2026-10-11)
- [Conformance](access-tier-v1/as-built-2026-10-11-8.md#conformance)
- [Verified and unverified (2026-10-11)](access-tier-v1/as-built-2026-10-11-9.md#verified-and-unverified-2026-10-11)
