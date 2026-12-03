# A2A extension: access tier (v1): 5. The agent's duties

This page is part of [A2A extension: access tier (v1)](../access-tier-v1.md).

## 5. The agent's duties

1. **Never exceed the tier.** Work done through a child counts as the agent's own. An agent under `plan` does not ask a
   sub-agent, or another agent, to change anything.
2. **Say which tier it worked under.** When the request activated the extension, the task's `metadata` carries
   `{"tier": "<tier>"}` under the URI: on the first `Task` of the stream (the one every `SendStreamingMessage` stream begins
   with), and again whenever the tier changes. It is never higher
   than the one named. When the tier mattered to an answer, the answer says so in words.
3. **Refuse clearly when a request needs more.** The agent does not do the act. It says what it did not do, why, and which tier
   the act needs, then does the rest of the work. This is an ordinary answer, not an A2A error, and it does not fail the task.

For example, under `auto`: "I did not delete `acme/old-widgets`. Deleting a repository needs the bypass tier and I am working
under auto. Pick bypass and send it again if you want it deleted. The other changes are done: ..."

| Situation | What the agent answers |
|---|---|
| The named tier is one it does not honour | an A2A error (its choice which: the orchestrator does not read it) |
| The extension is activated and `tier` is missing or not one of the four | an A2A error |
| A request needs a higher tier than the one in force | an answer that declines the act and names the tier |
| The extension is not activated | it reads no tier and works under `default` |

## 6. The orchestrator's own messages, and sub-agents

**On the thread's behalf: the tier of the person's last message.** Some messages the orchestrator sends to the thread's agent
continue the person's work without the person writing them. Each is sent under the tier the person's last message of the job was
sent under (the job's last chosen tier), so that the agent does not work on it at its own `default`, which may be wider than what
the person chose. A rework of a job the person ran at `edits` is sent at `edits`, not at `auto`:

| The message | Its tier |
|---|---|
| the rework of the verification gate: a failed check, a CI report from a webhook, a verifier's findings, a timer that ends a wait | the job's last chosen tier |
| the delegation of an A2UI action the person took | the job's last chosen tier, **capped by the role's `maxTier`** of the person who takes it and checked against the live card, like an answer |
| an **answer** to a blocked job, and a message that comes through a surface that cannot name a tier (the MCP surface: `answer` and the messages it posts to a thread) **while the job is unfinished** | the job's last chosen tier, **capped by the role's `maxTier` of whoever gives it** (the lower of the two) and **rounded down to the highest tier the live card still honours**, never raised |
| a message the person writes in the web | the one it names. When it names none, the web sent no pick, and the orchestrator decides ([section 7](7-the-orchestrator.md#7-the-orchestrator)): none for a person with no cap, else the highest tier the agent offers within the cap |
| the **first message** of a thread that names none, and an MCP `start_job` | decided as above: none for a person with no cap, else the highest tier within the cap. There is no choice to continue |
| a message from the MCP surface to a thread whose job is **finished** | it starts a new job: decided as a first message, never the tier of the job before |
| an **edit** that names none | the tier of the message it replaces, capped and rounded down as an answer is |
| a **fork's first message** that names none | decided as a first message |

"The job's last chosen tier" is the tier of the person's newest message of the job (a message that names none sets none). A Stop &
send starts the next job under the tier of the newest of its messages that named one. A tier is never carried from one job to
the next: the message that starts a job sets it.

**When a cap applies and no tier could be decided, the cap is what travels.** A message of a capped person whose agent's card
offered no tier when the message was written has no tier to pin ([section 7](7-the-orchestrator.md#7-the-orchestrator)), but the cap is still a fact
about it. It is logged on the `user_message` (`tierCap`, omitted otherwise), kept on the job (`Job.tier_cap`) and carried by every
row the job writes for that message and on its behalf: the delegation, a steer and the delegation it may become, the held text of a
Stop & send, a cancel the agent refused, a redelivered message, the delegation of an action, and every rework (a `tierCap` beside
`tier` on the `delegate`, `steer` and action outbox rows). When it sends, the dispatcher reads the live card ([section 7](7-the-orchestrator.md#7-the-orchestrator)):
a card that still lists no tier gets the plain message; one that lists tiers by then gets the highest one within the lower of its
`default` and the cap. So a coder redeployed with `access-tier/v1` while a job of a capped person is queued, retried or reworked is
never run at its own `auto`. The action on a surface is logged with the tier and cap it went out under (`ui_action.tier`,
`ui_action.tierCap`), so the log records the tier a lowered action went out under, and with it what its reworks were sent under.

If the card no longer honours that tier when the orchestrator sends, it sends nothing and the job fails, as for any tier
([section 7](7-the-orchestrator.md#7-the-orchestrator)): the person's limit is never replaced by the agent's default. A tier that an answer, an MCP
message, an action or an edit inherits is **rounded down** to the highest tier the live card still honours (never raised); a card
that no longer lists the extension, or lists no tier that low, is refused (**422**: "start a new chat", the chat's choice cannot be
kept) before anything is written.

The role's cap is checked each time the orchestrator writes a message: for a tier the person names, for one that is inherited (a cap
lowered since lowers it, and the job continues under the lower tier, which is also what a later rework is sent under) and for one it
decides. The dispatcher that sends a rework has no principal, so the rework goes under the tier already pinned on the job, or under
the cap pinned on it when there was no tier to pin. An agent the registry cannot place when an answer is written keeps what the answer
continues the same way: the job's tier, lowered to the cap and never raised, or the cap when the job has no tier (the answer is
not given the job's uncapped tier, and a tier is never dropped). The dispatcher checks it against the live card when it sends.

**The tier of a parent is not passed to children; the person's cap is.** The orchestrator sends no tier on:

- a verifier's task, or any other task the orchestrator starts for **another** agent;
- an [`ask_agent`](../thread-tools-v1/ask-agent.md#ask_agent) child task **when no role of the person caps the mentioned agent**: an asked agent
  works under its own default.

A **mention** is the one place where one agent's work reaches another that the person did not open a thread with, so it must not be a
way round the person's role. When a message mentions an agent, the orchestrator pins on the mention the cap of the person's roles on
**that** agent (`mentions[].tierCap`, written by the application, never read from a client; none when no role of theirs caps it). The
`ask_agent` row carries it, and the dispatcher sends the ask under the highest tier the asked agent's live card offers within the
lower of its `default` and the cap. This is not the parent's tier passed down: a thread at `bypass` whose person is capped at `plan`
on the mentioned coder asks it at `plan`, and a thread at `plan` whose person has no cap on the coder asks it at none. An asked agent
that offers no tier within the cap, or lists the extension badly, is **not asked**: the ask fails (no task is started) and
`ask_finished` says why. A card that lists no tier is asked as it always was, and the cap waits for the day it does.

Each agent decides what its own children may do: its sub-agents ([ADR 0050](../../architecture/09-architecture-decisions.md)), a
process it starts, an agent it asks. How it limits them is its business and its vendor's. A2A delegation stays plain.

Why: a permission that flows down a delegation needs every agent on the way to understand it, and the first one that does not
makes the model false or the delegation impossible. It would tie what the orchestrator sends to one vendor's idea of a permission,
and make it hard to swap adam-rs for kagent or any other A2A agent. The orchestrator cannot see inside a task either, so it could
not enforce it. The price is real: a person who picks `plan` trusts the agent they talk to to keep its helpers to it
([duty 1](#5-the-agents-duties)). The log shows what each agent did. The thread's own agent is different: it is the one the person
talks to, and what the orchestrator sends it on the person's behalf continues the person's choice.
