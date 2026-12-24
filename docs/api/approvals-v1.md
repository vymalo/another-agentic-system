---
sidebarTitle: "Approvals (v1)"
---

# A2A extension: approvals (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/approvals/v1`
- **Status:** ⚠️ partial · experimental, proposed for the owner to accept. Built: the ask, its log, the answer and its guards, for the embedded engine and for a cloud agent (A2A). For a cloud agent it is **off** until `approvals.enabled` is set. The run API and the web card are not built.
- **Decided in:** [ADR 0135](../architecture/09-architecture-decisions.md) (proposed), [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** this system. **Served by:** agents that hold a call for the person's yes. **Used by:** the orchestrator and clients. MUST, SHOULD, MAY: RFC 2119.

## Purpose

A tool call can need the person's yes. Today it is a question in words: the status says `input_required` and the person types `yes` or `no`. A screen cannot draw the tool and two buttons from that, and any message text can decide the call.

With this extension the agent says which call it holds, in data. A client draws the tool, the question and the arguments with Allow and Refuse. The answer names the call by its id and is not a message. An agent that does not list the extension keeps the question in words.

![The ask and the answer](approvals-v1/flow.svg)

## 1. The card

The agent lists the URI in `capabilities.extensions`, with no `params`. The live card is read for every message, never cached ([ADR 0008](../architecture/09-architecture-decisions.md)).

## 2. The switch

The orchestrator activates the extension for a request only when `approvals.enabled` is `true` ([configuration](config/agents/steps-and-asks.md)) **and** the live card lists the URI. Otherwise the agent asks in words, and an ask it sends anyway is dropped. Turn it on only when every client people use draws the ask: while a call waits, words are refused. The embedded engine does not read the switch.

## Parts

- [The ask](approvals-v1/ask.md) and [the answer](approvals-v1/answer.md).
- [Guards of the answer](approvals-v1/guards.md).
- [What is built today](approvals-v1/built.md).
