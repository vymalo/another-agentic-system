# web — chat surface

Next.js (App Router, TypeScript strict), [shadcn/ui](https://ui.shadcn.com/) on Tailwind v4 and
[assistant-ui](https://www.assistant-ui.com/) on **AG-UI**: the conversation is the orchestrator's
[AG-UI 1.0](../docs/api/agui.md) projection of the event log, rendered by
`@assistant-ui/react-ag-ui`. It lets the owner pick an agent (and a release, when the agent offers
one), start threads, follow up, answer an interrupt, cancel and watch progress live (the agent's words as they are
written, [Live text](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#live-text); under a verification gate: the attempt it is on, each check and its findings, and the rework), see what the
agents shared (pull requests, branches, CI runs, files, links) in a panel beside the conversation, and it keeps
following a thread that another tab or the orchestrator itself moves. Decisions:
[ADR 0012](../docs/architecture/09-architecture-decisions.md) (AG-UI as the user-facing
protocol), [ADR 0006](../docs/architecture/09-architecture-decisions.md) (assistant-ui),
[ADR 0011](../docs/architecture/09-architecture-decisions.md) (UI kit and layout);
release picker: [ADR 0008](../docs/architecture/09-architecture-decisions.md).

The UI renders what the server says. It never invents state: "running" is the thread state the
server sent, a refused send is taken back out of the transcript, and everything after a reload is
the log replayed.

## What it looks like

Screenshots of the real UI, taken by `pnpm screens` against the mock server ([Layout](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#layout)), so the agents, titles and
wording are the mock's, not a real agent's. Every state, on a desktop and on a phone, in light and in dark, is in
[`e2e/__screens__/`](e2e/__screens__/); the pictures here follow your browser's colour scheme.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/desktop-dark-done-pull-request.png">
  <img src="e2e/__screens__/desktop-light-done-pull-request.png" alt="A finished job in the chat. Left: the thread list. Middle: the coder’s answer under the line “9 steps · 4s”, with a code block and a pull request card with a View pull request button. Right: the Activity panel listing the steps, from reading the code to the passing checks and the opened pull request." width="720">
</picture>

*A finished job: the threads on the left, the answer and its pull request in the reading column, the steps in the panel on the right.*

| A new chat | The agent menu |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/desktop-dark-empty-thread.png"><img src="e2e/__screens__/desktop-light-empty-thread.png" alt="A new chat: the panda mark over the greeting “What should we get done?”, a line on what the chosen agent, Coder, does, a message box and four suggestion chips. The thread list on the left is empty." width="400"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/desktop-dark-agent-menu.png"><img src="e2e/__screens__/desktop-light-agent-menu.png" alt="The agent menu open over a new chat: three agents (Coder, Reviewer, Verifier) with one line each and a check on the chosen one, then the release channels production and staging, and three revisions." width="400"></picture> |

| The panel's Sources tab | A thread waiting for the person |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/desktop-dark-panel-sources.png"><img src="e2e/__screens__/desktop-light-panel-sources.png" alt="A finished thread with the panel on its Sources tab: a branch and a pull request, a passed CI check and a link, each with a Turn 1 button." width="400"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/desktop-dark-your-turn.png"><img src="e2e/__screens__/desktop-light-your-turn.png" alt="A thread that waits for the person. The agent asks “Should I deploy to staging or straight to production?”, with a “Waiting for your reply” chip under it. The pill in the top bar reads Your turn, the message box says Reply… and the panel shows two steps." width="400"></picture> |

On a phone the thread list and the panel are sheets:

| The thread list | A finished turn | The panel |
|---|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/mobile-dark-sidebar.png"><img src="e2e/__screens__/mobile-light-sidebar.png" alt="A phone: the thread list as a sheet that slides in from the left, with the panda mark and wordmark, a New chat button, the titles of the chats under a Chats heading and a collapsed Archived heading at the bottom." width="200"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/mobile-dark-done-pull-request.png"><img src="e2e/__screens__/mobile-light-done-pull-request.png" alt="A phone: the end of a finished turn, with the answer’s code block, the pull request card and its View pull request button, and the message box. The pill in the top bar reads Done." width="200"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="e2e/__screens__/mobile-dark-panel-activity.png"><img src="e2e/__screens__/mobile-light-panel-activity.png" alt="A phone: the panel as a sheet from the bottom, on its Activity tab, over the dimmed chat. It lists the turn’s steps and ends in a passed CI check with a View run link." width="200"></picture> |

## Suggestions

*Added 2026-11-28 ([ADR 0035](../docs/architecture/09-architecture-decisions.md), its amendment of that day, ANR-1407).* After a
job's final answer (`done` or `blocked`) the orchestrator's own model writes at most three things the person could say next,
from the conversation's last exchange only. They are a card of their own, scoped to the job:
`ACTIVITY_SNAPSHOT{messageId: "suggestions-<job>", activityType: "vymalo.suggestions", content: {job, suggestions, at}}`
(at most three strings of at most 80 characters each). The model answers after the job's end, so the card normally arrives in a
producer-initiated run of its own that holds it and closes at once; a run that holds nothing else is no turn.

- **Under the last answer**, the chips of the newest job that has them (`suggestion-chips.tsx`). A tap **fills the message box**
  with the suggestion's text and focuses it; it **never sends** and starts no run ([ADR 0013](../docs/architecture/09-architecture-decisions.md),
  rule 7). The card of an older job is not drawn: a suggestion belongs to the job whose final answer it follows.
- **Nothing else.** There is no `thread.suggestions` member of the snapshot and no field of the thread resource; the export
  holds the `thread_suggested` event with every other event, and a fork inherits none of its parent's suggestions (its own jobs
  ask again). The mock's `suggest` script writes the `suggestions` golden, and `mock/golden.test.ts` compares it.
- **Parsing.** `parseSuggestions` in `lib/agui/vymalo.ts` needs a `job` >= 1 and at least one suggestion of 1 to 80
  characters; it drops what the contract does not allow (a non-string, an empty one, a longer one) and draws the rest as text.

## Questions

*Added 2026-12-07 ([ADR 0129](../docs/architecture/09-architecture-decisions.md)).* When an agent pauses with a question
set, the chat shows it one question at a time. It has a review and **Not now**. What it shows, how it checks and what it
sends: [Questions in the chat](QUESTIONS.md).

## Scripts

```sh
pnpm install
pnpm dev:mock      # mock contract server on :4010 + the app on :3000
pnpm dev           # the app only; put something that serves /rpc/*, /public/rpc/* and /api/* in front of it (the API is CrateStack RPC, below)
pnpm check         # Biome (lint + format), CI mode
pnpm gen:api       # the API clients, generated from ../orchestrator/schema/*.cstack into src/lib/api/generated (gitignored; dev, build, typecheck and test run it first)
pnpm typecheck     # the generated clients + tsc
pnpm test          # vitest: the RPC client and its streams, ThreadAgent, the goldens through the runtime, the app in jsdom, the mock
pnpm build         # the static export to out/, then each page's script hashes (Static export)
pnpm start         # out/ on :3000 with the image's headers and rewrites (scripts/serve-static.ts); `start:e2e` also forwards /rpc, /public/rpc, /api, /oauth2 to the mock
pnpm test:e2e      # Playwright + axe + Lighthouse (>= 95 accessibility) against the mock orchestrator
pnpm test:e2e:session  # Playwright on a build with the edge's sign-in built in: the session refresh and the sign-in popup (Signing in again)
pnpm test:e2e:browser  # Playwright on a build and a mock that is the issuer (MOCK_BROWSER_AUTH=1): the web's own tokens, DPoP, files as blobs, the policy (Signing in itself)
pnpm test:e2e:system   # Playwright against the REAL orchestrator, see "System tests"
pnpm catalog:lock [<version>]   # rewrite the UI catalog's lock after a change (see "The UI catalog")
pnpm screens       # the screenshots of e2e/__screens__/ (mock server, production build)
pnpm brand:icons   # regenerate the icons from public/brand/panda.svg (Playwright's Chromium)
```

Playwright uses the browser Playwright pins (`@playwright/test` is pinned exactly; CI runs
`playwright install --with-deps chromium`).

## The API: CrateStack RPC

The orchestrator serves the chat API only as CrateStack RPC ([ADR 0125](../docs/architecture/09-architecture-decisions.md)). That is `POST /rpc/procedure.<name>` behind the identity layer and `POST /public/rpc/procedure.<name>` without it. `../orchestrator/schema/chat.cstack` and `public.cstack` describe them. Nothing of the clients is committed. `pnpm gen:api` runs
`cratestack generate-typescript` (`@cratestack/cli`, pinned in `package.json`) on each schema into `src/lib/api/generated/`, and
`dev`, `build`, `typecheck` and `test` run it first.

- **Calls** (`src/lib/api/rpc.ts`, `client.ts`): `api.getThread({ threadId })` answers `{ data, error, response }`, as the hooks
  have always read it. A refusal is an `ApiProblem` (`status`, the old `code`, `detail`); a success is always 200. What the RPC error does not carry is gone. That is the members of the old problem other than `code` (`at`, `offset`, `question`, `rule`, `limit`, ...). It is also the headers of a handler's answer (`Retry-After`, `Location`, `ETag`). CrateStack writes an absent optional as
  `null`; the app reads it as absent (`absent()`), except the few members whose `null` is an answer (`NULLABLE_MEMBERS`).
- **Streams** (`apiFrames`): `runAgent` and the connects answer a sequence of CBOR items. Each item is an `AguiFrame`: an event with the `id` that closes its group, a cursor, or a keep-alive. They are read one at a time as the bytes arrive (`application/cbor-seq`). The request is JSON and the items are CBOR. `stream-codec.ts` is pure JavaScript, because the browser build of `@cratestack/cbor` is WebAssembly, which the page's content security policy does not allow. A refusal before the stream opens is its one item, an `RpcRefusal` here.
  `ThreadAgent` feeds `frame.event` to the same AG-UI handling as before and resumes with `lastEventId` = the `id` of the last group.
- **Auth**: the requests go through the same authenticated `fetch`; the DPoP proof binds `POST` and `/rpc/procedure.<name>`.
- **Still plain HTTP**: `GET /api/threads/{id}/export`, the artifact downloads, `POST /api/threads/{id}/attachments`.
- **The mock** (`mock/`) serves the procedures through the same route table as the orchestrator's forwarder. `mock/rpc-routes.ts` is held to `registry.rs` and to the schemas by `mock/routes.test.ts`. Its tests are held to the schemas too (`mock/cstack-schema.ts`).

## System tests

`pnpm test:e2e:system` runs the UI in Chromium against the **real orchestrator**, with no mock of the API. It uses the `orchestrator` binary on Postgres, and two scripted A2A agents from `orch-fake-agent` (a test-only binary of the orchestrator workspace). It uses the production build of this app, with `/rpc/*`, `/public/rpc/*` and `/api/*` rewritten to the orchestrator. Identity plays oauth2-proxy: the browser
context sends `X-Auth-Request-Email` and the orchestrator runs without `AUTH_DEV_USER`.

```sh
(cd ../orchestrator && cargo build --locked -p orchestrator -p orch-testsupport \
  --bin orchestrator --bin orch-fake-agent)
createdb orch_system            # empty and dedicated: the tests TRUNCATE it
export ORCH_BIN=$PWD/../orchestrator/target/debug/orchestrator
export FAKE_AGENT_BIN=$PWD/../orchestrator/target/debug/orch-fake-agent
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/orch_system
pnpm test:e2e:system
```

| Port | What |
|---|---|
| 3100 | the app (`pnpm build:system`, then `scripts/serve-static.ts`, which forwards `/rpc`, `/public/rpc` and `/api` to the orchestrator) |
| 8080 | the orchestrator |
| 4020 | fake-agent control: `POST /__control/{coder,plain}/release-gate`, `GET /__control/{coder,plain}/calls` |
| 4021, 4022 | the `coder` (with release channels) and `plain` fake agents (`gated` is `plain` again, under the verification gate) |
| 3101 | `reconnect.spec.ts` only: a TCP forwarder in front of the app that cuts the connect stream |

`e2e-system/*.spec.ts` cover forking (`fork.spec.ts`: Fork from here and another agent in the menu, then the fake agent's `recall`: its call journal shows one message that starts with the conversation, in the fork's own A2A context; `branches.spec.ts`: an edited message, whose agent is told the conversation before it and nothing after, and the two versions as siblings in `/branches`), the identity through the rewrite (and 401, user isolation, and another
user running into a thread id), the create/echo lifecycle (and the log behind it, read as the
connect stream), agent text, ask and answer on the same A2A task (a `resume`), cancel reaching the
agent, the failure shape, the 409 on a finished thread, releases, a dropped stream, a SIGKILLed
orchestrator, history by URL (the connect stream closes on a finished thread), paging of the
thread list, and A2UI (the fake agent's `ui` surface drawn, the button answering the agent's open
question as an action with no message and no `resume`, delivered to the same A2A task; `ui-delete`; a
payload the orchestrator refuses), the UI catalog and Choices (`choices.spec.ts`: the fake agents list `ui-catalog/v1` through `FAKE_AGENT_EXTENSIONS` in `playwright.system.config.ts`; the web's catalog goes with the run that creates the thread, whole, and the agent is told it inline; the fake agent's `choices` draws a Choices under it, the answers reach the agent as one action with the catalog as a reference, and the log holds the `ui_catalog` event once, first), and the verification gate (`gated` is the `plain` fake agent under `gate: {require: [agent-checks]}` in `e2e-system/agents.yaml`: `verify-red-once` is sent back in a new task of the same context and ends done on attempt 2 of 3, `verify-red` ends `checks_failed` after three, `verify-pass` is green at once). Every test starts on an empty database; the orchestrator log of a run is
`e2e-system/.run/orchestrator.log`. CI runs it as the `system-e2e` job of
`.github/workflows/system.yml`.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- Contract
- The chat layer
- Opening a long thread
- Verification (the gate)
- The step tree
- The answer and the working text
- Live text
- Thinking
- Token usage
- The usage page
- My tool servers
- Trusted components
- Access tier
- Searching threads
- A person's prompt library
- The agent's own commands
- A thread's description
- MCP servers attached to a conversation
- Sending while the agent works
- Mentioning agents
- Asked agents
- Subagents (child sessions)
- Who you are and what you may do
- Share a conversation
- A2UI surfaces
- Icons, and the words that stay
- Theme
- The interface language
- Layout
- Mock server
- Tests
- Image
