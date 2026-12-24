---
sidebarTitle: "Kombi roles (v1)"
---

# Kombi roles (v1): an assistant or a cloud agent

- **Status:** built in the orchestrator. The app shows it behind a capability flag until this release is in production.
- **Covers:** the field `role` of a cloud agent and what the picker offers. It also covers where a GitHub run goes, the removed field `githubCall` and why it needs no migration.

## The field

A Kombi is a person's own cloud agent. It has one setting besides its text, `role`, on `CloudAgentForm` and `CloudAgent`. It is not the field `kind` (`folder` or `coder`), which says what runs on the platform.

| Field | Value | What it means |
|---|---|---|
| `role` | `agent` (default) | A cloud agent made from a template. Each new chat is a new thread. The picker offers it like any agent. |
| `role` | `assistant` | One long chat with memory: the main thread of [`openMainThread`](main-thread-v1.md). The app pins that chat. The picker does not offer it. |

A form may leave `role` out. A create then makes an `agent`, so a client that predates the field changes nothing. An edit that leaves it out keeps what the Kombi has. An edit that names it changes it. A word that is not in the table is a body that is not the form (`400`).

## What each call changes

| Procedure | Change |
|---|---|
| `createCloudAgent`, `updateCloudAgent` | The form takes `role`. The answer holds it, always. |
| `listMyCloudAgents` | Each entry holds `role`. |
| `listAgents` | Leaves out the caller's own assistants and those [shared with them](shared-cloud-agents-v1.md). Every other agent is listed as before. |
| `openMainThread` | Unchanged. The app calls it for an assistant, and for any Kombi it opens as one chat. |
| `listHookThreads`, `listThreads` | Unchanged. |

No policy changes: every procedure above keeps `auth() != null`, and a person reaches their own Kombis and those [shared with them](shared-cloud-agents-v1.md).

## Where a call from GitHub goes

The webhook decides whether a delivery starts a run. A run always goes to a thread of its own: a GitHub run, which is a [hook thread](hook-threads-v1.md). The role does not change that. The run is out of the chat list and in the list of `listHookThreads`. A later delivery for the same issue or pull request goes to the thread the first made.

Each message a delivery writes is a background message of the source `notification` ([message kinds](message-kinds-v1.md)).

## The removed field `githubCall`

Release 0.52.0 added a second field, `githubCall` (`read_only` or `chat`), which let a Kombi take a GitHub call in its chat. We removed it, and `CloudAgent` and `CloudAgentForm` no longer hold it. The server reads a body that still names it and drops the word. An answer never holds it. A row that a 0.52.0 server wrote with it reads as before, and the key goes at its next write. This changes the contract of `createCloudAgent`, `updateCloudAgent` and `listMyCloudAgents`. The server refuses an app built with the 0.52.0 contract (`415`) on those three calls until it updates.

## A webhook's thread is hidden by default

Say a thread's first message carries the key of a GitHub App delivery (`github-app:`), and the thread names no hook origin. The orchestrator then makes it a hook thread of the origin `unknown`, so it stays out of the chat list.

## No migration

The orchestrator keeps a Kombi's form as JSON. `role` is optional in that JSON and a form that holds the default writes no key. A row written before `role` existed reads as an `agent`. No row is rewritten.
