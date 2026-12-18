# A2A extension: network tier (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/network-tier/v1`
- **Status:** 🚧 planned · **accepted (2026-11-26)**, with the ADR's two amendments; nothing is built. Proposed 2026-10-11, at the owner's request. Acceptance covers the ADR's
  decisions 1 to 10 and the three tier words `offline`, `allow-list` and `open`; the status codes, the error texts and the
  configuration keys here stay proposed, for the owner to confirm. The amendments:
  **`allow-list` is the deployment's list, never the person's**, and **a tier the agent cannot enforce is not listed on its card**.
- **Decided in:** [ADR 0062](../architecture/09-architecture-decisions.md); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md). It is the sibling of the access tier ([ADR 0061](../architecture/09-architecture-decisions.md), [`access-tier-v1.md`](access-tier-v1.md), *proposed; the
  orchestrator and the web are built against mocks*): the same shape, a different axis.
- **Defined by:** the orchestrator. **Used by:** agents that run code or fetch from a network they control (adam-coder and `adam-agent` first, whose run pods can be limited — and only where an egress proxy makes the tier a boundary, or they list no tier at all;
  their side is a pull request in adam-rs).

## Purpose

The owner, 2026-10-11: "We should have more concepts like that [thread-tools/v1] too. E.g for the permission tier, the networking tier or even the raw model and OpenAI
compatible server configuration."

A person says, **for one message**, how much network what the agent runs may reach: `offline`, `allow-list` or `open`. The agent keeps to it. Nothing is passed to its children.

The tier governs **what the agent runs and fetches** (a build, an install, a script, a fetch tool). It does **not** govern the agent's own channels: its model endpoint, the
orchestrator's thread-tools and [`model-relay/v1`](model-relay-v1.md) endpoints and the files host of [`uploads/v1`](uploads-v1.md). An agent without those channels cannot work, so `offline` leaves them.

An agent whose card does not list the extension is unchanged: the same request as before, no header, no metadata, no control in the web.

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension with the tiers it **enforces** and its default. Keeps what it runs to the tier a message names, says which tier it worked under, and says which tier a failed step needed. Decides alone what its own children may reach. |
| **Orchestrator** | Reads the card live. Checks the shape, the person's role cap and that the live card honours the tier. Logs the choice on the message, activates the extension and sends the choice on that message only. Sends nothing to any other task. Enforces nothing. |
| **Web** | Shows a chip in the composer, only for an agent whose card lists the extension. Sends the choice with each message once the person has picked one. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Person, Web (composer), Orchestrator, Event log, Agent (card lists network-tier/v1).
  autonumber
  actor P as Person
  participant W as Web (composer)
  participant O as Orchestrator
  participant L as Event log
  participant A as Agent (card lists network-tier/v1)

  W->>O: capabilities of the agent, and GET /api/me
  O->>A: read the card (live)
  O-->>W: custom[network-tier/v1] {tiers, default}, maxNetworkTier of the person's roles
  P->>W: picks offline, writes a message
  W->>O: POST run, forwardedProps["vymalo.networkTier"] = "offline"
  O->>O: shape (400), role cap (422)
  O->>A: read the card (live), is offline honoured? (422, 503)
  O->>L: user_message {text, networkTier: offline}
  O->>A: read the card again at the send
  O->>A: SendStreamingMessage, A2A-Extensions: network-tier/v1, metadata {tier: offline}
  A-->>O: Task working, metadata {tier: offline}
  O->>L: agent_status working {networkTier: offline}
  A->>A: what it runs reaches only its own channels
  A-->>O: completed, and "installing the crate needs allow-list"
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  accDescr: A state diagram with 11 states: Hidden, Offered, Unpicked, Picked, PlainSent, Refused, Recorded, NotSent, Sent, Applied, Declined.
  [*] --> Hidden: the card does not list the extension, or lists it badly
  [*] --> Offered: the card lists it with tiers and a default
  Offered --> Unpicked: the person picks nothing
  Offered --> Picked: the person picks a tier the agent enforces and the role allows
  Unpicked --> PlainSent: no tier named, the extension is not activated, the agent works under its default
  Picked --> Refused: malformed (400), above the cap (422), not honoured by the live card (422), card unreadable (503)
  Picked --> Recorded: user_message.networkTier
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

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/network-tier/v1",
 "description": "Keeps what it runs to the network tier the person picks for each message.",
 "required": false, "params": {"tiers": ["offline", "allow-list", "open"], "default": "open"}}
```

That card is the card of an agent **behind the egress proxy**, which can keep all three; `tiers` below says what an agent
that cannot does.

| Param | Meaning |
|---|---|
| `tiers` | Required. A non-empty list of the tiers the agent **enforces**, each of the three at most once. A tier the agent cannot enforce is **not listed** (the owner's amendment of 2026-11-26). Two consequences, said outright: an agent that can cut the network but cannot apply the deployment's list lists `["offline", "open"]`, not `["offline", "allow-list"]`; and an agent that can keep **no** tier — a laptop with no egress proxy, where `open` would also reach private ranges and the metadata address, refused at every tier — lists **no tier at all**, which means it does not list the extension and gets plain A2A with no chip, since `tiers` must be non-empty. |
| `default` | Required. One of `tiers`: what the agent works under when no message names a tier. adam's is `open`, which is what its run pods allow today. A deployment may set it lower. |

`required` stays `false`. The orchestrator reads the card on **every send**, never caches it, and fails closed: the extension is used when the URI is listed exactly **and** `params` are well-formed.
The AG-UI capabilities document carries `custom[<uri>] = {tiers, default}` so the web can draw the chip before anything is sent ([`agui.md`](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document), updated by the pull request that builds this).

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage` **only when** the person's message names a tier **and** the live card lists
the URI and its `tiers` contain that tier. A message that names no tier does not activate it. An agent MUST NOT read a tier from a message that did not activate the extension.

## 3. The three tiers

A closed list ([ADR 0004](../architecture/09-architecture-decisions.md)), ordered by how much network: `offline` < `allow-list` < `open`.

| Tier | What the agent's code may reach |
|---|---|
| `offline` | Nothing but the agent's own channels. No package registry, no forge, no web. A step that needs one fails. Local work (reading, editing, building from what is already on disk, committing) is unaffected. |
| `allow-list` | `offline`, plus the hosts of **the deployment's list**: the package registries and the forge the work needs. The list is the agent's deployment's, not the orchestrator's and not the person's. For example (the deployment's choice, **not** a contract, hostnames *unverified*): `crates.io`, `registry.npmjs.org`, `pypi.org`, `github.com`. |
| `open` | The public internet, as the agent's deployment allows. **Private and link-local ranges and the cloud metadata address stay refused at every tier.** |

What is outside a tier, the agent does **not** reach by another route: no mirror it was not given, no tunnel, no tool that fetches for it. The step fails, and the agent says which tier it needed
([duty 3](#5-the-agents-duties)).

The tier is independent of the access tier: a person may pick `edits` and `offline`, or `plan` and `open`. Neither widens the other. The network tier never grants what the deployment's own network
policy withheld ([section 9](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#9-security)).

## 4. The message

An ordinary A2A user message with the tier in its metadata under the URI:

```json
{"message": {
  "role": "user",
  "messageId": "msg-01927a4e-9c10-7000-8000-00000000002f",
  "contextId": "01927a4e-3b00-7000-8000-000000000001",
  "parts": [{"text": "update the lock file and open a pull request"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/network-tier/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/network-tier/v1": {"tier": "allow-list"}}
}}
```

| Member | Meaning |
|---|---|
| `tier` | Required once the extension is activated: `offline`, `allow-list` or `open`, lower case, a hyphen in the middle one. Unknown members are ignored. |

It rides on the message for the reason the access tier does: a message is where A2A puts a client's data for an extension, the choice is the person's and made again for each message, and the
orchestrator remembers nothing. It rides with whatever the other extensions put on the same message and on a message sent while the agent works ([`steer/v1`](steer-v1.md)).

**What the agent does with it:**

1. **From its next step**, never in the middle of a tool call it has started. A lower tier holds as soon as the call in flight is over, and applies to every connection opened after.
2. **The newest message wins.** A message that names a tier sets the task's tier; one that names none leaves it. A task that has none works under `default`.
3. **A task never inherits.** A new task in the same context starts from `default`.
4. **Only a message sets it.** The model, a tool result, a file or an asked agent never raises it.
5. **An activated message with no valid `tier`**, or a tier outside the agent's `tiers`, is refused with an A2A error. The agent never rounds up.

## 5. The agent's duties

1. **Never exceed the tier.** What a child process or sub-agent of the agent's own runs counts as the agent's own.
2. **Say which tier it worked under.** When the request activated the extension, the task's `metadata` carries `{"tier": "<tier>"}` under the URI on the first `Task` of the stream and whenever it changes.
3. **Say which tier a failed step needed.** A step that fails for lack of network under a tier below `open` is not retried by another route. The agent says what failed, why, and the lowest tier that would let it
   (`allow-list` for a registry on the list, `open` otherwise), then does the rest. An ordinary answer, not an A2A error.

| Situation | What the agent answers |
|---|---|
| The named tier is one it does not honour | an A2A error (its choice which: the orchestrator does not read it) |
| The extension is activated and `tier` is missing or not one of the three | an A2A error |
| A step needs more network than the tier gives | an answer that names the tier it needs |
| The extension is not activated | it reads no tier and works under `default` |

## More of this page

These sections are on pages of their own:

- [6. Sub-agents: nothing is passed down](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#6-sub-agents-nothing-is-passed-down)
- [7. The orchestrator](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#7-the-orchestrator)
- [8. Roles and the web](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#8-roles-and-the-web)
- [9. Security](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#9-security)
- [Adam's way: a sketch](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#adams-way-a-sketch)
- [What the build changes](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#what-the-build-changes)
- [Conformance](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#conformance)
- [Verified and unverified (2026-10-11)](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#verified-and-unverified-2026-10-11)
