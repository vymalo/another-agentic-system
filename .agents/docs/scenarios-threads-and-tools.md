# Scenarios, part 2 — threads, tools and the coder

For agents. This page continues [the scenarios](scenarios.md), which says how the scripts work.

## A thread: title, description, fork, rail, search, prompts, delete, share

- `cargo xtask dev e2e title` — a thread is titled by the orchestrator's own model after the agent's first reply; a person's rename is final
- `cargo xtask dev e2e description` — a finished job gets the thread a description from a model of its own at an endpoint of its own, with the configured guidance; a person's description is final and a fork has it
- `cargo xtask dev e2e fork` — a finished thread is forked through the API. The fork's first message reaches the agent with the conversation it continues in front of it. The mock agent's request journal shows it.
- `cargo xtask dev e2e rail` — the person's own list of threads, ADR 0042. It pins, orders, archives and ejects over `arrangeThread`. A fork is nested under its parent. None of it is in the log.
- `cargo xtask dev e2e search` — a person searches their own threads, ADR 0068. `search@example.com` makes three threads of `mock-coder` with words made up for the run. `POST /api/search/threads` finds them by a word, a prefix and with accents folded. The agent's final answer is found too. A title ranks first. Archived threads are in by default and out when asked. A fork's copied messages are its parent's. The administrator finds none of it. Text that looks like SQL is words. The refusals carry their codes. A deleted thread is gone at once. No word of a query is in the orchestrator's log. Unrun until CI has run it.
- `cargo xtask dev e2e prompts` — a person's prompt library, ADR 0070. `prompts@example.com`, with the role `prompt-sharer`, saves a prompt with a select and a scale. The owner lists summaries and renders it on the server (the option's label, nothing sent). What the contract refuses is refused. The owner shares it with `prompt-team`. A person of that team reads and renders it, never learns the author and gets 404 for a write. A person outside the audience and `admin` get 404. Without `prompts.share`, a person gets 403 for a share and can still unshare. The limit is 100. A stale delete is 409. No word of a prompt is in the orchestrator's log. It needs no agent. Unrun until CI has run it.
- `cargo xtask dev e2e delete` — deleting a thread erases it, ADR 0043. A thread that works gets 409 `thread_active`. The owner's delete erases the thread, its files in the artifact volume and its link. A fork stays whole. Anybody else gets 404, and so does a second delete. A model's late reply for a deleted thread is dropped and counted. It needs docker, to read the volume.
- `cargo xtask dev e2e account` — deleting an account erases the person, ADR 0098. `eraser@example.com` has the role `eraser`, the only one with `account.delete`. The person has threads with files, a share link and an MCP server with a sealed token. A person without the permission gets 403. Another person's account is 404. A wrong confirmation is 400 `confirmation_mismatch`. A thread that works is 409 `account_busy`. Each leaves everything as it was. The erase says what it did and what it cannot do. Then the threads, link, files, servers and database rows are gone, and a second call is 404. `eraser-2@example.com` keeps all of theirs, and no token is in an answer or the log. It needs docker, to read the volume and the database. Unrun until CI has run it.
- `cargo xtask dev e2e share` — sharing a thread by a revocable link through the real edge, ADR 0040. At the cap `internal` another signed-in user reads the link, and every write by them is refused. A new link kills the old one. Revoking is a 404 and ends an open stream. The scenario then restarts the orchestrator, only it, on a copy of its file that says `public`, and puts it back. At `public` an anonymous `curl` reads the link with no e-mail and no step input or output, and a fork is private. The cap `internal` makes a public link a 404 again. `/` and `/threads/x` still go to sign-in and `/api/threads` is 401, so the edge lets through the public link and nothing wider. Needs docker compose

## Platform and access

- `cargo xtask dev e2e registry` — the platform's registry, ADR 0045. Its agent is listed after the static ones with the releases of its own card. An agent added shows up with no restart. A registry that is down leaves the static agents, and the UI says so. An agent's `audience` decides who sees it: `dev` does not see `platform-restricted`, the no-audience agent or the malformed one. `holder@example.com` sees the restricted one and `admin` all four. A hidden agent is answered as one that does not exist, body for body
- `cargo xtask dev e2e rbac` — `GET /api/me` for four users; a user sees only their threads, and so does an administrator. Nobody reads another's thread: 404 for every role (ADR 0039). A wrong audience is 401. `chat-only` is refused the coder and listed only the chat
- `cargo xtask dev e2e block` — the kill switch, with `moderator@example.com`, who holds `person.block` and no `admin`. A person without it gets 403. Blocking `blocked@example.com` cancels the job that works. A message and a new thread then get 403 `person_blocked`. They still read their thread. Another person's work goes on. The lift lets them work again, and the list keeps who, when and why.

## People's own MCP servers

- `cargo xtask dev e2e user-tools` — the MCP servers people add themselves, ADR 0046. `tool-maker` holds `tools.user.add`. They add a server with no authentication, one with a bearer token and one with an API key. They list, rename, re-key, move and delete them. A stale revision, the ninth server and a URL the guard refuses are refused. Another person's server is a 404, and a user without the permission is 403. The secrets are sealed in Postgres and in no answer or log. Needs no agent
- `cargo xtask dev e2e user-tools-relay` — an agent calls a person's own server, ADR 0046 slice 5. `tool-maker` adds "My search" with a token made up for the run. `mock-mcp-search` accepts any token that starts with `MOCK_MCP_TOKEN_PREFIX`. It journals the SHA-256 of the one each call carried, its `Host`, and every request that reached it. A chat is created with the server's `u-` id attached. Its scripted model, `[mock:own-search]`, calls `<u-id>__web_search`, a name it reads from the request with WireMock's templating. That is one step with `icon: mcp-server:<u-id>` and the server's name as its label. The mock is sent exactly that token, which is in no answer, export, frame, model request, journal or log. Another person naming the id is 422. The same person with the role taken away (`OIDC_ROLES=user` of `cargo xtask dev auth-header`, the same subject) has the server detached in the commit of their next message. With the role back, a `PUT` attaches it and a message calls it. A detach answers without the tool. `mock-mcp-search.strangers.test` is an alias of the mock that only a `*.strangers.test` entry of `userToolServers.egress.allow` admits, and a `*.` entry never lifts the private ban. It is accepted and attached, and refused at the connection with nothing sent to the mock under that name. A wrong key is a 401, `needs_reauth`, and an attach refused with `tool_server_needs_auth`. A new key makes it work

## The window tools

- `cargo xtask dev e2e windows` — the window tools, ADR 0092 slice 3, on the fake adapter. The orchestrator is built with the Cargo feature `window-fake`, which `compose.yaml` and `coder-e2e.yml` pass as `ORCH_FEATURES`. `GET /api/config` says `windows: {adapters: ["fake"]}`. The chat's scripted model, the script `[mock:window]` of `mock-persona`, calls `window_open` on a public address. It then calls `window_look` and `window_close` on the window the open result named, read from the request. The frame is an `artifact:` reference and never bytes, and the last result is `{"closed":true}`. Skipped when the build lacks the feature, a failure in CI.

## The coder

- `cargo xtask dev e2e folder` — the coder restarted on an edited copy of its folder
- `cargo xtask dev e2e coder` — chat to pull request.
  - The coder's work is a tree of steps with each tool step's input and output, and its answer is shown live.
  - GitHub is read over MCP. The credential is a token or, with `GITHUB_AUTH=app`, a GitHub App.
- `cargo xtask dev e2e workspace` — the coder needs no repository: a repository it creates, or a second one it adds, only after the person answers a form with yes
- `cargo xtask dev e2e artifact` — the coder, listed as `coder-share` with no gate, makes an SVG, a PNG and a JSON file. It shares them with `share_file`.
  - The log keeps only references. A surface places two as `Image`s after the files.
  - The API serves the bytes to the owner, the SVG sanitized. Another user gets 404.
  - Its script `[mock:share]` is ours in `dev/wiremock/coder-share/`, mounted beside the vendored mappings.
- `cargo xtask ci upload-e2e` — a large file goes by reference. It needs `dev/compose.upload.yaml` and `COMPOSE_PROFILES=app,s3`, with the bucket made first by `run --rm rustfs-bucket`. The orchestrator keeps files in RustFS with `artifacts.upload` on. The coder as `coder-share`, script `[mock:upload]` (`dev/wiremock/coder-upload/`, ours), makes an 11 MiB file and shares it.
  - The model reads "Shared big.bin (application/octet-stream) by upload". RustFS holds `threads/<thread>/<sha256>` with the file's size and type.
  - The thread has one file artifact, in the frames and the log, and it is a reference. Frames, log and export hold no bucket URL, signature or `uploadId`.
  - The owner reads the same bytes inline and as a download. Another user gets 404.
  - It is not in `cargo xtask dev e2e-all` because it needs the override. Unrun until CI has run it.
- `cargo xtask dev e2e person` — a linked GitHub account on the real coder (ADR 0064). `coder-person` is told who the person is and holds a lease key. Its GitHub is `mock-github-person` (`dev/wiremock/github-person`); its script is `[mock:person]` (`dev/wiremock/coder-person`)
  - With no link, the clone is refused, the step says so, and GitHub is not asked. After the unlink the same holds, and the grant is deleted at GitHub.
  - A repository the person may push to is cloned, pushed and has a pull request. One lease serves it all, and a token about to end is refreshed first.
  - A repository GitHub answers 404 for is refused, and the git server's log shows no request of the coder. One the person may only read is cloned and not pushed.
  - A 401 leads to one new lease. With the mock stopped the coder refuses, and never uses its own credential.
  - Deleting a thread leaves the link. No planted token is in an answer, a frame, an export, a model request, a log or a dump of the two databases.
  - It needs docker: it reads the git server's log and stops the mock. Not proven: GitHub.com, the web's `/links` page, and lease renewal: the orchestrator offers it, and the coder doesn't use it.
- `cargo xtask dev e2e kagent` — needs a kind cluster and the override above, `KAGENT_VERSION=0.10` or `1.x`. The orchestrator talks to a kagent agent over plain A2A 1.0. The agent is listed. A first message that names no contextId is answered, and the thread's binding adopts kagent's context (ADR 0055: kagent refuses one it did not assign). A second message continues it, and the run starts and finishes. A call with no bearer and a made-up contextId are recorded as findings. 1.x adds a paused task shown as `blocked`. CI is `kagent-e2e.yml`: the light 0.10 job runs on every pull request that touches the A2A client, the dispatcher or the stores. The 1.x job runs weekly.

## Runners and helpers

- `cargo xtask dev e2e verify`, `cargo xtask dev e2e verifier`, `cargo xtask dev e2e ci`, `cargo xtask dev e2e mcp`, `cargo xtask dev e2e split`, plus `cargo xtask dev e2e-all` (all but split and
  kagent). Also `cargo xtask check mocks` and `check agent-mocks`.
- `cargo xtask dev export-thread` saves a thread as one JSON file to send a developer: the command form of the web's Export JSON.
- CI runs them in `coder-e2e.yml`, and `check mocks` and `check agent-mocks` in `compose.yml`. `dev/README.md` documents the scenarios.
