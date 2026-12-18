# Local development stack

## Test it locally

One command starts the whole system on your machine, **offline and deterministic**: the chat UI, the
orchestrator, Postgres, the default agent (adam-coder) and a scripted model, GitHub, git remote and CI for it, and two more
agents beside it, a chat and a researcher ([Several agents](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#several-agents)), behind a real sign-in against a mock issuer
([Sign in](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#sign-in-a-mock-issuer-and-oauth2-proxy)). No
account, no API key, no network after the images are built. Every credential in it is a dummy and every port is
bound to `127.0.0.1`.

### What you need

| | |
|---|---|
| Docker Compose | v2 (`docker compose version`); **v2.24.4 or newer** for `compose.live.yaml`, which uses the `!override` tag that older versions do not parse (the version is from Docker's documentation, *not run* on that release; this stack was checked with v5.1.1). |
| Disk and memory | About 10 GB of free disk and 8 GB of memory for Docker: the coder image is 2.9 GB, and the Rust and web builds add several more. *An estimate, not measured.* |
| CPU | `linux/amd64`. The coder image has no arm64 build, so `compose.yaml` names the platform and an ARM machine (Apple Silicon) runs it under emulation (slower; your Docker setup must have emulation enabled). |
| Host tools | `curl`, `jq`, `git` and `openssl`, for the scenario scripts, and `ss`, `netstat` or `lsof` for `cargo xtask check ports` (not for the stack), and `node` 22 or newer for `dev/locale-real-e2e.sh`, which builds its run body with the web's own builder (TypeScript, loaded by Node's type stripping). |
| Free ports (all on 127.0.0.1) | **8080** the edge (chat, API, MCP, webhooks), 5432 Postgres, 8081 to 8083 the mock agents, 8085 the mock GitHub MCP server, 8090 the coder, 8091 to 8093 its model, GitHub and git mocks, 8094 the chat's and researcher's model, 8096 the mock web search, 8097 the chat, 8098 the researcher, 8099 the mock issuer, 8100 the browser, 9000 RustFS. Each has a variable (`EDGE_PORT`, `MOCK_OIDC_PORT`, `POSTGRES_PORT`, `CODER_PORT`, `CHAT_PORT`, `RESEARCHER_PORT`, `BROWSER_PORT`, `RUSTFS_PORT`, `MOCK_*_PORT`, `GIT_SERVER_PORT`; see [`.env.example`](../.env.example)) if it clashes. |

### Start it

**One stack per worktree, without doing anything.** `compose.yaml` names no compose project, so Docker
Compose derives it from the directory the file is in: the main checkout's stack is
`another-agentic-system`, and a worktree at `../wt-fix` gets `wt-fix`. A `docker compose up` in one
worktree therefore cannot recreate another's containers with its own settings (sys#393), and the
`COMPOSE_PROJECT_NAME` variable still overrides both when you want a name of your own.

Host ports are not per project: a second stack, a local Postgres or anything else holding 5432, 8080 or one of the
mocks' ports makes Compose fail with `port is already allocated` and no word about which variable moves it. Ask first —
it names the variable and a free port beside it:

```sh
cargo xtask check ports                      # every published port of compose.yaml
POSTGRES_PORT=15432 cargo xtask check ports  # what it would say with that variable set
```

```sh
docker compose --profile app up --build
```

The first run pulls the coder (2.9 GB; the chat and the researcher run from the same image, so it is pulled once) and builds the orchestrator (Rust: several minutes), the web UI, the git
server and the mock CI; a later run takes seconds. The logs stream in this terminal and Ctrl-C stops it. To run it in the
background and return when everything is healthy: `docker compose --profile app up -d --build --wait`. It is ready
when `docker compose --profile app ps` shows `edge`, `coder`, `chat` and `researcher` as `healthy` (the orchestrator has no health check
of its own: the edge probes it). `docker compose --profile app down -v` stops it and forgets the databases and the
pushed branches (`-v` matters: see [Troubleshooting](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#troubleshooting)).

### Where things are

| What | URL | Notes |
|---|---|---|
| The chat UI | http://127.0.0.1:8080 | The coder is preselected. You are signed in as `dev@example.com` without typing anything: a real oauth2-proxy sends the browser to a mock issuer that approves it ([Sign in](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#sign-in-a-mock-issuer-and-oauth2-proxy); as an administrator: `http://127.0.0.1:8099/login-as?user=admin@example.com` first) |
| The API | `POST http://127.0.0.1:8080/rpc/procedure.<name>`, for example `procedure.listAgents`, `procedure.listThreads`, `procedure.getMe` | The chat API is CrateStack RPC since 0.18 ([`orchestrator/schema`](../orchestrator/schema)); it wants `Authorization: Bearer <token>` (`dev/auth-header.sh` prints a header line with one). A run is the stream procedure `runAgent`; the procedures with no sign-in are under `/public/rpc/`. The scripts call them with [`lib/rpc.sh`](lib/rpc.sh) (`rpc listAgents`, `rpc getThread threadId="$id"`); its header lists the functions |
| The mock issuer | http://127.0.0.1:8099 | `/.well-known/openid-configuration`, `/authorize`, `/token`, `/jwks`, `/login-as?user=`, and, for the browser web's public client (ADR 0054), `/revoke` and `/logout`; the users and their roles are [`mock-oidc/users.json`](mock-oidc/users.json) |
| MCP | http://127.0.0.1:8080/mcp | Bearer token `dev-mcp-token-0123456789abcdef0123456789` (static, not a token of the issuer: it does not go through oauth2-proxy); see [Connect Claude Code](#connect-claude-code-over-mcp) |
| Webhooks | `POST http://127.0.0.1:8080/webhooks/github` and `/webhooks/ci` | Signed with the dummy secret `dev-webhook-secret-0123456789abcdef0123`, no identity. `mock-ci` posts here on its own; [`ci-webhook.sh`](ci-webhook.sh) plays a CI by hand |
| Probes | http://127.0.0.1:8080/healthz, `/readyz` | |
| The mocks' journals | http://127.0.0.1:8091/__admin/requests (the coder's model), :8094 (the model of the chat and the researcher), :8092 (GitHub), :8085 (the GitHub MCP server), :8081 (mock agent), :8083 (verifier) | What each mock was asked, and `/unmatched` for what it did not know |
| The git remote | http://127.0.0.1:8093/local/sandbox.git | Seeded (with `local/library.git`, which only a second repository of a workspace reads); the branches the coder pushes are here, and so are the repositories it creates under `scratch/` ([Workspaces](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#workspaces-github-over-mcp-and-a-github-app-the-coder-without-a-repository)). `/__repos/` lists what it holds, as JSON |
| The mock web search | http://127.0.0.1:8096/mcp (MCP, bearer `dev-search-token`), `/__journal` | An MCP server with one canned `web_search` tool; [Mock web search (MCP)](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#mock-web-search-mcp) |
| The mock push service | https://127.0.0.1:8107 (`GET /__admin/deliveries`) | A Web Push service with the stack's own CA; [The notification scenario](#the-notification-scenario) |

### Share a chat with a developer

When something goes wrong in a thread (a step or a card that looks wrong, a job that ended where you did not expect), send the developer
the whole thread as one file. In the chat, **Export JSON** in the thread's options menu (the `…` in the top bar) downloads `thread-<id>.json`. From a
terminal, with the stack up:

```sh
dev/export-thread.sh <thread-id>              # writes thread-<thread-id>.json here; the id is in the address bar, /threads/<id>
dev/export-thread.sh <thread-id> chat.json    # or name the file ("-" writes it to stdout)
```

The file is the answer of the `exportThread` procedure of [`orchestrator/schema/chat/files.cstack`](../orchestrator/schema/chat/files.cstack); ADR 0133 removed its plain route. That answer is a stream of file frames, which the script reads as JSON and joins into the document.
It is a versioned document (`format` `another-agentic-system/thread-export`, `version` 1). It holds the thread and its **full job**
(the gate, the attempt, the pushed commit, what each check said). It holds the agent binding too, and **every event of the log in order**.
Those events are your messages, every agent status and artifact, the check, CI and verifier results, each rework and the state changes. Everything the chat and its panel draw is drawn from that log.
**Read it before you send it.** It holds what you and the agents wrote in the thread, and your e-mail address as the author of your messages. It never holds a credential of the orchestrator. No bearer token, webhook secret or database URL is ever written to the log. But a
person can paste anything into a chat. Only the owner of a thread can export it (another identity gets a 404, as when reading it).
`coder-e2e.sh` and `verify-e2e.sh` export the thread they drive and check what is in the file.

### Connect Claude Code over MCP

The stack serves the orchestrator's MCP server at `http://127.0.0.1:8080/mcp` ([ADR 0019](../docs/architecture/09-architecture-decisions.md)).
With the stack up:

```sh
claude mcp add --transport http orchestrator http://127.0.0.1:8080/mcp \
  --header "Authorization: Bearer dev-mcp-token-0123456789abcdef0123456789"
```

[`mcp.json.example`](mcp.json.example) is the same for a client that reads a JSON file (Claude Code's `.mcp.json`, opencode
and most others). Then ask Claude to list the agents and start a job on `mock-coder` ("start a job with mock-coder: add a
health endpoint"); the tools are `list_agents`, `start_job`, `get_job`, `wait_for_job`, `answer` and `cancel_job`, and the answer of
`start_job` carries a `web_url`: the same job is in the chat, because the token belongs to `dev@example.com`. More in
[The MCP server](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#the-mcp-server). *Claude Code and opencode against this server have not been run; `curl` and rmcp's own client have.*

### One project per checkout

`compose.yaml` pins no project `name:`, so Compose names the project after the checkout's directory.
The main clone (`another-agentic-system`) gets `another-agentic-system`, and a worktree at `/tmp/wt-a` gets `wt-a`.
Containers, networks and volumes are prefixed with it, so `docker compose up` in one worktree never
recreates another's stack, and `docker compose down -v` removes only that project's volumes.
Host ports are not per project: two stacks side by side need different `*_PORT` values (`POSTGRES_PORT=15432`, ...).
`cargo xtask ci compose-project` checks that two checkouts give two names (also in CI).

**Two stacks side by side, in two checkouts** — the recipe, with a worktree `../wt-fix`. The first stack holds the
defaults of every port it publishes, so the second moves all of them, not three: `--suggest` prints exactly the
assignments to paste.

```sh
# in the main checkout, on the default ports
docker compose --profile app up -d --wait

# in ../wt-fix, on ports of its own; its project name is `wt-fix`, from the directory
eval "$(cargo xtask check ports --suggest)"
docker compose --profile app up -d --wait
```

`docker compose down -v` in either one stops and forgets **that** project only: the other keeps its volume and its data
(*verified 2026-11-28* by `dev/stack-isolation-e2e.sh`, which is also a step of the `Compose` workflow). The same script
shows the failure the rule prevents: two checkouts under **one shared project name** are one project, and the second
one's `down -v` takes the first's data with it. It needs Docker, starts only `postgres`, picks free ports and removes
every project and directory it makes.

## A team chat

Three mock agents form a team: a preset, a hand-off between members, a checkpoint you approve, and the log that says who spoke. Run `dev/team-e2e.sh`, or follow the steps by hand in [Run a team chat locally](../docs/guides/run-a-team-chat-locally.md). The mock is `dev/wiremock/team/` (`mock-team`, port `MOCK_TEAM_PORT`, 8108). `dev/team-lead-e2e.sh` adds a lead that reads its thread with `read_thread` and the summary: `team-lead` is a folder agent (`dev/agents/team-lead/agent`) on a scripted model (`mock-team-lead`, `dev/wiremock/model/mappings/team-lead.json`).

## The notification scenario

`dev/notify-e2e.sh` proves a push notification from the log of a thread to a device, on the local stack (`notify` in `dev/e2e-all.sh`). The stack has a push service of its own, `mock-push`, which speaks https with a throwaway CA. What the scenario checks, and how to read the mock by hand: [`mock-push/README.md`](mock-push/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- How the orchestrator is configured
- Try it in the chat
- Sign in: a mock issuer and oauth2-proxy
- Tokens in the browser: the web signs in itself (ADR 0054)
- Run the scenarios
- Going live
- Troubleshooting
- Services
- The edge and oauth2-proxy
- The default agent
- Change what the coder says
- Workspaces, GitHub over MCP and a GitHub App: the coder without a repository
- Several agents
- Add a fourth agent by writing a folder
- The MCP server
- The thread tools
- The window tools
- Tools per conversation
- The scenario (`dev/tools-e2e.sh`)
- People's own MCP servers
- Authorizing an OAuth server
- The scenario (`dev/user-tools-e2e.sh`)
- The relay scenario (`dev/user-tools-relay-e2e.sh`)
- Sending while an agent works: steer and Stop & send
- Choices: the coder asks with a form
- Cards and Mermaid: the researcher answers with cards and a graph
- Steps and live text: the coder shows its work as a tree, and its words as it writes them
- The agent registry
- Who may use a platform agent: the audience
- A person's own agent: made on the first message, resumed on the next (ANR-806)
- Thread titles: the orchestrator asks a model
- Thread descriptions: a second model call, with a model and a prompt of its own
- Mentions: one sentence, three agents
- The browser agent: a folder with obscura beside it
- Token usage: the tokens of each model call
- The usage ledger: a person's month, priced
- Access tier: how much the agent may do on its own
- The interface's language, sent as a hint
- Child sessions: a helper is a thread
- Forking a thread
- The thread list: pin, order, archive and eject
- Searching your threads
- A person's prompt library
- Deleting a thread
- Share a conversation
- Files from agents: the artifact store
- The scenario: an agent hands over a file (`dev/artifact-e2e.sh`)
- kagent: an agent on Kubernetes, over plain A2A
- What kagent 0.10 is, as far as the orchestrator is concerned
- What kagent 1.x is, as far as the orchestrator is concerned
- What the scenario records, and what it asserts
- What the orchestrator does not have with a kagent agent
- The split profile: a control plane and two workers
- Mock agent scenarios
- Verification (the gate)
- Verifier (the verifier agent of the gate)
- CI (the gate, by webhook)
- Release channels (`mock-agent-releases`)
- Limits
- Web search for real
- Mock web search (MCP)
- Driving it
- The orchestrator on the host
- An agent inside the orchestrator (`agent-local`)
- The Rust test against the mocks
- Changing a mock
- What was checked
- Load test
