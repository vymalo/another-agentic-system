---
sidebarTitle: "Approvals (v1)"
---

# A2A extension: approvals (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/approvals/v1`
- **Status:** ⚠️ partial · experimental, proposed for the owner to accept. Built for the **embedded engine only**: the ask, its log, the answer and its guards. The cloud agent (A2A), the run API and the web card are not built.
- **Decided in:** [ADR 0135](../architecture/09-architecture-decisions.md) (proposed), [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** this system. **Served by:** agents that hold a call for the person's yes. **Used by:** the orchestrator and clients. MUST, SHOULD, MAY: RFC 2119.

## Purpose

A tool call can need the person's yes. Today it is a question in words: the status says `input_required` and the person types `yes` or `no`. A screen cannot draw the tool and two buttons from that, and any message text can decide the call.

With this extension the agent says which call it holds, in data. A client draws the tool, the question and the arguments with Allow and Refuse. The answer names the call by its id and is not a message. An agent that does not list the extension keeps the question in words.

![The ask and the answer](approvals-v1/flow.svg)

## 1. The card

The agent lists the URI in `capabilities.extensions`, with no `params`. The live card is read for every message, never cached ([ADR 0008](../architecture/09-architecture-decisions.md)).

## Parts

- [The ask](approvals-v1/ask.md) and [the answer](approvals-v1/answer.md).
- [Guards of the answer](approvals-v1/guards.md).
- [What is built today](approvals-v1/built.md).
