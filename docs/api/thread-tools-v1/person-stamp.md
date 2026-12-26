# Thread tools: a server that takes the person's stamp

Part of [attached servers](attached-servers-and-the-relay-slice-8.md). Built and off by default ([its keys](../config/tools/tool-servers-person-stamp.md)).

![Which Kombi and which person a tool server is told, and who refuses](person-stamp.svg)

Every request of the orchestrator to such a server carries all of these, once each:

| Header | Value |
|---|---|
| `x-edge-verified` | `1` |
| `x-edge-sub`, `x-account-id` | the owner of the thread, whoever asked the agent |
| `x-edge-kind` | `orchestrator`: no device of the person's signed this request |
| `x-edge-agent` | the id of the agent that calls, read from its token |

- **Whole or not sent.** With no person, no agent, an e-mail address or a `svc:` name, nothing goes out, and the call fails.
- **Never where somebody else has written.** That is a [GitHub run](../hook-threads-v1.md), a thread a GitHub review was written in, or an imported conversation. It is also a thread in which another agent of the team, or one that was asked, is a Kombi somebody else made. Forks and helper threads of these count too. It is for good: the words stay in the agent's context. The server's tools are then not on the endpoint.
- **Never to a server a person added.**

In a chat of a [shared project](../shared-projects-v1/services.md#documents) one server alone gets the stamp, with one header more.

## What the server must check

1. The person may read what the address names, **at every call**.
2. What the address names belongs to `x-edge-agent`, **even when the person owns it**. The Kombi's creator writes the address, and another person's stamp goes with it. Without this check, a creator could point their Kombi at that person's documents.

## One address per Kombi

A form's `toolBindings` holds the last segment: 1 to 64 of `A-Z a-z 0-9 _ -`. The offer marks such a server with `perAgent: true`. Only the owner reads or changes it. An edit that leaves it out keeps it. A Kombi with none has none of the server's tools. Nobody attaches the server to a thread: the Kombi has it in every thread.
