---
sidebarTitle: "Kombi roles (v1)"
---

# Kombi roles (v1): an assistant or a cloud agent, and what a call from GitHub does

- **Status:** built in the orchestrator. The app shows it behind a capability flag until this release is in production.
- **Covers:** the fields `role` and `githubCall` of a cloud agent, what the picker offers, where a GitHub run goes, and why no migration is needed.

## The two fields

A Kombi is a person's own cloud agent. It has two settings, both on `CloudAgentForm` and `CloudAgent`. Neither is the field `kind` (`folder` or `coder`), which says what runs on the platform.

| Field | Value | What it means |
|---|---|---|
| `role` | `agent` (default) | A cloud agent made from a template. Each new chat is a new thread. The picker offers it like any agent. |
| `role` | `assistant` | One long chat with memory: the main thread of [`openMainThread`](main-thread-v1.md). The app pins that chat. The picker does not offer it. |
| `githubCall` | `read_only` (default) | A call from GitHub starts a [hook thread](hook-threads-v1.md). It is out of the chat list and in the list of GitHub runs. |
| `githubCall` | `chat` | The call is a message in the Kombi's chat. The person gets the notices every chat has. It is no GitHub run. |

A form may leave both out. A create then makes an `agent` that is `read_only`, so a client that predates the fields changes nothing. An edit that leaves one out keeps what the Kombi has. An edit that names one changes it. A word that is not in the table is a body that is not the form (`400`).

## What each call changes

| Procedure | Change |
|---|---|
| `createCloudAgent`, `updateCloudAgent` | The form takes `role` and `githubCall`. The answer holds both, always. |
| `listMyCloudAgents` | Each entry holds `role` and `githubCall`. |
| `listAgents` | Leaves out the caller's own assistants. Every other agent is listed as before. |
| `openMainThread` | Unchanged. The app calls it for an assistant, and for any Kombi it opens as one chat. |
| `listHookThreads`, `listThreads` | Unchanged. |

No policy changes: every procedure above keeps `auth() != null`, and a person reaches their own Kombis alone.

## Where a call from GitHub goes

The webhook decides whether a delivery starts a run. The Kombi's settings decide where the run goes.

| `githubCall` | Role | A new run is |
|---|---|---|
| `read_only` | any | A hook thread, as before. |
| `chat` | `assistant` | A message in the main thread, which the call opens if the person has none. |
| `chat` | `agent` | A new chat of the person's, one for each issue or pull request. A later delivery for the same issue goes to it. |

A Kombi that is not the caller's is `read_only` for the caller. A call that starts a team goes to a hook thread. A delivery for an issue that already has a thread goes to that thread, whatever the setting is now.

## A webhook's thread is hidden by default

Say a thread's first message carries the key of a GitHub App delivery (`github-app:`), and the thread names no hook origin. The orchestrator then makes it a hook thread of the origin `unknown`, so it stays out of the chat list. Only a request that says it is a chat (the `chat` setting above) shows. No such thread exists today, so no data changes.

## No migration

The orchestrator keeps a Kombi's form as JSON. Both fields are optional in that JSON and a form that holds a default writes no key. A row written before this change reads as an `agent` that is `read_only`. A replica that predates the fields reads every row of a person who never set them. No row is rewritten.
