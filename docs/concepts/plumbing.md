# Plumbing

The terms of how work moves. Back to [Concepts](../concepts.md).

## Dispatcher

The worker loop that carries a command to an agent and brings back what the agent reports. Any replica may run it. [Event flow](../orchestrator/event-flow.md)

## Outbox

The table of commands the core decided on, written in the same transaction as the state change. A row that dies re-enters the core as a delivery failure: the thread goes `blocked` (retryable) or `failed`, never on as if it was sent. [Command lifecycle](../orchestrator/outbox-lifecycle.md)

## Inbox

The table where input that no person is waiting on is stored before it is applied: CI reports from webhooks, and timers. A person's message does not pass through it. ADR 0016

## Control plane and worker

The *control plane* serves the HTTP API and sends no work to an agent. A *worker* runs the dispatcher and the other background work. By default one process is both (`all`). They meet only in Postgres, so each scales alone. These are not a person's roles. [Process roles](../orchestrator/process-roles.md), ADR 0015

## How the terms relate

![The web talks to the control plane, which appends to the event log and writes the outbox. The worker claims the outbox, calls the remote A2A agent and appends events. Webhooks fill the inbox, which the worker claims.](plumbing-terms.svg)
