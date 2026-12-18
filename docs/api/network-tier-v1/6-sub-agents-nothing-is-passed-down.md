# A2A extension: network tier (v1): 6. Sub-agents: nothing is passed down

This page is part of [A2A extension: network tier (v1)](../network-tier-v1.md).

## 6. Sub-agents: nothing is passed down

The orchestrator sends a tier only on **the person's message to the thread's agent**. It sends none on an [`ask_agent`](../thread-tools-v1/ask-agent.md#ask_agent) child task, a verifier's task or any other task it starts
for an agent, nor on a message that comes through the MCP surface, a webhook or a timer. An asked agent works under its own deployment's network and its own default. The reasons are the access tier's:
a restriction that flows down a delegation needs every agent on the way to understand it and ties the orchestrator to one vendor's idea of it.

## 7. The orchestrator

The web sends the choice on the run that carries the message: `forwardedProps["vymalo.networkTier"] = "offline"` ([`agui.md`](../agui/reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)); `null` or no member means no choice. Before
**anything** is written the orchestrator checks:

| Check | Refused as |
|---|---|
| The member is a string, one of the three | **400** |
| The person's roles allow the tier ([section 8](#8-roles-and-the-web)) | **422** "the network tier 'open' is above what your role allows" |
| The thread's agent: its live card lists the extension and its `tiers` contain it | **422** "this agent does not take the network tier 'offline'" |
| The card cannot be read | **503**, retryable; nothing is written |

A tier is **never silently dropped**: ignoring it would run the agent under its default, perhaps `open`, for a person who asked for `offline`. A run that has no message to put it on (a cancel, an A2UI action,
an attach) is checked for its shape and the member is ignored with a warning.

A tier that passes is stored **as sent** in the `user_message` event (`networkTier`, omitted when none), so an export shows it, and projected as `TEXT_MESSAGE_START.metadata["vymalo.networkTier"]`. **At the send**
the dispatcher reads the card again: if it no longer honours the tier, the job **fails** with "the agent no longer takes the network tier 'offline'" and nothing is sent, never the default. The orchestrator records the
echo on the job's `agent_status` event (`data.networkTier`, proposed) and compares nothing: an agent that lists the extension and works above its tier has a defect it cannot see.

## 8. Roles and the web

**One optional line caps the highest tier a role may pick:** `auth.roles.<role>.maxNetworkTier`, one of the three (absent: no cap; a person with several roles has the highest cap; a value outside the three is
exit 78 naming the key, as `maxTier` of the access tier would be). It is a ceiling, not a permission. `GET /api/me` gains `maxNetworkTier`, a hint for the screen, never a check; the cap is checked once, when the
message is written ([`config.md`](../config/roles-and-permissions/every-key-continued.md#roles-and-permissions) for how roles are read).

**The web** draws a chip beside the access tier's in the composer's toolbar, **only when** the selected agent's capabilities document has `custom[<uri>]`. Hidden otherwise: no disabled
control, no placeholder. It offers the agent's `tiers` up to the person's cap, each with its one-line meaning, shows the agent's `default` until the person picks (and then sends **no** tier), and once picked sends
that tier with every message of the thread, kept in the browser, forgotten when the agent no longer honours it or the cap no longer allows it. A thread the person may read and not change has no chip. A message
shows the tier it was sent under. No screenshot yet: the web's own screens (`pnpm screens`) come with the pull request that builds the chip.

## 9. Security

- **A listed tier is a boundary of the agent's deployment, not a promise — and still not something the orchestrator can check.** The card lists only tiers the agent enforces (the owner's amendment of 2026-11-26), so a tier it cannot keep is never offered; what the orchestrator cannot see is an agent that lists the extension and works above its tier. What makes it a boundary is where the agent runs: [adam's way](#adams-way-a-sketch) puts the network between the agent's code
  and the world. A deployment that needs a boundary gives the agent's pods no route.
- **A tier only narrows.** It never grants what the deployment's network policy, the credentials or the forge's own rules withheld. The metadata address and private ranges are refused at every tier.
- **Only the person's message sets it** ([section 4](../network-tier-v1/message.md#4-the-message), rule 4). The MCP surface, webhooks and timers send none.
- **The servers a person attached to the thread are not governed.** They are called by the orchestrator, by the person's explicit choice ([ADR 0024](../../architecture/09-architecture-decisions.md)),
  not by the agent's code. Open question 78 asks whether `offline` should hide them.
- **The echo is read as one of three words.** Anything else is dropped and counted, and never fails a task.

## Adam's way: a sketch

*Sketch only: adam-rs designs and builds its side in its own ADR. It is here so the contract can be seen to be implementable.* adam-rs's coder can run each active run in a pod of its own, whose NetworkPolicy
today allows DNS and the internet except private ranges, link-local and the pod and service CIDRs (*verified 2026-10-11*: `deploy/coder/templates/run-pods-networkpolicy.yaml` and `deploy/coder/README.md` of adam-rs at
the pin `5581d40`, read with `git show` in a local clone).

```mermaid
sequenceDiagram
  accTitle: Interaction: adam's way: a sketch
  accDescr: A sequence diagram, between Coder (agent process), Run pod (its code), Egress proxy, The network.
  autonumber
  participant C as Coder (agent process)
  participant R as Run pod (its code)
  participant X as Egress proxy
  participant N as The network

  C->>X: PUT /runs/RUN {tier: allow-list} (admin port, the coder only)
  R->>X: CONNECT crates.io:443, Proxy-Authorization of this run
  X->>X: the run's tier, the host on the list, the address not private
  X->>N: connect (the proxy resolves the name)
  X-->>R: 200, a tunnel
  R->>X: CONNECT example.org:443
  X-->>R: 403, not on the list for allow-list
  Note over R,N: the pod's NetworkPolicy allows egress to the proxy and the agent's own channels only
```

- The **run pod's NetworkPolicy** allows egress only to the **egress proxy** and to the agent's own channels (the model gateway, the orchestrator's thread-tools and relay), **no DNS**: the proxy resolves names, so
  the pod cannot tunnel through DNS. The pod gets `HTTPS_PROXY` with a credential of its own run.
- The **proxy applies the tier per run.** `offline`: every `CONNECT` refused. `allow-list`: the target must match the deployment's list. `open`: any target whose **resolved address** is not private (so a
  rebinding name gets no gap). The coder sets a run's tier on the proxy when a message names one, and the run reverts to `default` for a new task.
- Tools that do not read a proxy setting (raw TCP, git over ssh) fail at every tier, which is what the tiers want. That each tool in the image reads `HTTPS_PROXY` is *unverified*.
- Which proxy (a configured HTTP proxy with per-user rules, or a small one of adam's own) is adam-rs's choice. Nothing here needs the orchestrator.

## What the build changes

| Place | Change |
|---|---|
| Orchestrator | the closed `NetworkTier` enum, the checks of [section 7](#7-the-orchestrator), `networkTier` on `user_message` and `agent_status`, the adapter that activates the extension, the dispatcher's second read of the card, `maxNetworkTier` on a role |
| [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json) | the event member, the inbound row and the projected metadata, `custom[<uri>]` with its params, `Me.maxNetworkTier`, `auth.roles.<role>.maxNetworkTier` |
| Web | the chip, `Me.maxNetworkTier`, the tier on a message |
| adam-rs | the card, the message, the echo and, for its run pods, the proxy above (its ADR) |

## Conformance

What a build is tested for (the orchestrator's fake agent plays the agent side):

- a card without the URI, or with bad `params`: no header, no `message.extensions`, no metadata, the request is what it is today; a message with a tier for such an agent is 422;
- a message that names no tier does not activate the extension on an agent that lists it;
- a tier above the cap is 422, a tier the card does not honour is 422, a card that cannot be read is 503, and nothing is written in any of them;
- the dispatcher refuses to send when the card stopped honouring the tier, and fails the job;
- no tier on an `ask_agent` child task, a verifier task, an MCP, webhook or timer message;
- the agent echoes the tier, refuses an unhonoured one, never inherits one across tasks, and says which tier a failed step needed;
- `dev/kagent-e2e.sh` passes unchanged.

## Verified and unverified (2026-10-11)

*Verified 2026-10-01* against the A2A specification, as recorded in [`steps-v1.md`](../steps-v1/3-the-report.md#verified-and-unverified-2026-10-01) and not re-read: extensions are objects of the card's
`AgentCapabilities` with `uri`, `description`, `required` and `params`; a client activates one with the `A2A-Extensions` header; extension data goes in `metadata`; a `SendStreamingMessage` stream that returns a task
begins with it ([`steer-v1.md`](../steer-v1.md#verified-and-unverified-2026-10-02)).

*Verified 2026-10-11:* adam-rs's run-pod NetworkPolicy at the pin (above).

*Unverified:* the hostnames named as examples; that each tool the coder runs (cargo, npm, pip, git) honours a proxy setting, and for a registry the hosts it needs; a proxy product's per-user rules; which A2A error an
agent answers with for a tier it does not honour; whether the cluster's network plugin enforces the policy (adam-rs's own page says the same for its policy).
