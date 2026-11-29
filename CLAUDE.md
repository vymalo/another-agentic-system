# Agent guide — another-agentic-system

`AGENTS.md` is a symlink to this file. Edit `CLAUDE.md` only.

## What this is

A protocol-agnostic **orchestration layer** for multi-agent work: a chat surface (Next.js + assistant-ui) and a stateless
Rust orchestrator over one Postgres event log. It drives any A2A agent, uses tools over MCP, reacts to webhooks, and can be
driven the same way. **Status (2026-10-03): the MVP is complete against its build order** (`docs/mvp.md`, ADR 0037,
proposed) — `orchestrator/` and `web/` carry every slice and every requirement of `docs/vision.md` that is not listed there
as post-MVP (the plan beyond it, "LibreChat-grade" with every API and the UI client-agnostic, is ADR 0067, proposed).
**Complete is not accepted:** everything is proven on mocks (`dev/` scenarios, Rust tests, the web's Playwright specs on its own
mock server); no live model, GitHub.com, platform or live web page was used (the browser agent, ADR 0057, reads a local page; the
browser in the football example is a mock), and the owner, who judged the first build not ready on 2026-10-01, has not tried this
state. What is built, how it is proven and what is not: `docs/vision.md`; the build order and the post-MVP list: `docs/mvp.md`.

## How we work

This repository follows AA-SSDLC. Load the `aa-ssdlc` skill before any change. It holds the
gates, the risk tiers and the documentation rules. Install or update the skills with
`npx skills add vaam-apps/aa-ssdlc`, pinned in `skills-lock.json`.

Rules of this repository that override the skills:

- ADRs use `write-adr`'s format and numbering in `docs/decisions/`, indexed in the README's Decisions table: not `aa-madr`'s template or front matter.
- Architecture is `docs/architecture.md` and `docs/orchestrator.md`, not `aa-arc42`'s file set.
- Open questions are never deleted: they move in `docs/open-questions.md` (see *Writing docs*).
- The *Invariants* below win over any skill.

## Layout

| Path | What |
|---|---|
| `ROADMAP.md`, `CONTRIBUTING.md`, `SECURITY.md` | The public front door of all four repositories: the roadmap to launch (milestones M1, M2, M4 and M5; M3, payments, pricing and any market plan are an operator's own and never written in these repositories; epics and tickets are GitHub issues, epics in this repo), how to contribute, and how to report a vulnerability. A change to a milestone, an epic or the order updates `ROADMAP.md` in the same PR |
| `docs/.vitepress/`, `docs/package.json` | The documentation site (VitePress 1.6.4 + `@vaam-apps/vitepress-md3`, pinned), built from `docs/` on GitHub Pages by `docs-site.yml`; `STRUCTURE.md` is the section structure the platform's site copies. `npm --prefix docs ci && npm --prefix docs run build` |
| `docs/architecture.md`, `docs/orchestrator.md` | Components, agent hosts, job flow and lifecycle; ports & adapters, event/command model, inbox/outbox, core types, data model, crate layout |
| `docs/decisions/NNNN-*.md` | ADRs |
| `docs/vision.md`, `docs/mvp.md`, `docs/open-questions.md`, `docs/lessons-from-agent-canvas.md` | What the system is meant to be (the owner's requirements) and what is missing; the build order; open, closed and moved questions; lessons from Agent Canvas as requirements |
| `tools/docs-check/`, `tools/agui-conformance/`, `tools/api-breaking-check/` | Diagram, link and image checker; the AG-UI goldens read through the reference client, `@ag-ui/client` 1.0.0; fails when a change to `docs/api/chat-api.yaml` breaks a client (all three also run in CI) |
| `compose.yaml`, `compose.live.yaml`, `.env.example`, `dev/` | Local stack; start at `dev/README.md` "Test it locally". `compose.yaml`: Postgres, WireMock A2A mock agents, and the `app` profile (orchestrator, configured by `dev/orchestrator.yaml` (`ORCH_CONFIG_FILE`, ADR 0034; `dev/orchestrator.live.yaml` for `compose.live.yaml`; secrets are `{ env }` references to dummy variables of the compose file), web, `edge` (Caddy) in front of a real oauth2-proxy (pinned by tag and digest; it lets exactly the public link of a shared thread through with no sign-in, the chart's three blocks, ADR 0040) and `mock-oidc`, a dependency-free mock OIDC issuer with users and roles (`dev/mock-oidc/`, `users.json`; ADR 0033), so the orchestrator runs `auth.mode: jwt` with the roles `user`, `admin`, `chat-only`, `tool-maker` (the one role that holds `tools.user.add`, ADR 0046) and `prompt-sharer` (the one that holds `prompts.share`, ADR 0070) and every script gets a token from `dev/auth-header.sh`, adam-coder the default agent, pinned by tag and digest, beside mocks and its agent folder (`dev/coder/agent/`, mounted at `/etc/adam/agent`: instructions and card read at startup, so a change needs a restart, no build) vendored from adam-rs into `dev/coder/`, see `dev/coder/UPSTREAM`; git-server; `mock-ci`, a CI stand-in that reports pushed commits to the webhook; `mock-mcp-search`, a dependency-free mock web-search MCP server, `dev/mock-mcp-search/` (live, `compose.live.yaml` swaps it for `searxng` and `searxng-mcp`, `dev/searxng-mcp/`, a dependency-free MCP server with `web_search` over a self-hosted SearXNG, Brave or Tavily and a `fetch` that reads a public page as text, SSRF-guarded: `dev/README.md` "Web search for real"); `mock-github-mcp`, the coder's read-only GitHub MCP server as a WireMock (vendored; the coder reads it through `GITHUB_MCP_URL` and sends the credentials of each call; `github-mcp`, the real server over http with no credential, is the coder's sidecar in its network namespace, idle offline and what `compose.live.yaml` reads; `dev/compose.github-app.yaml` runs the coder as a GitHub App with `GITHUB_APP_OWNERS`, no pinned installation); `dev/compose.kagent.yaml`, an override for the kagent scenarios that gives the orchestrator one agents file (`dev/kagent/agents.yaml`, or `KAGENT_AGENTS_FILE=./dev/kagent/agents-0.10.yaml`: one kagent agent by its card URL), joins it to the docker network `kind` of a kind cluster that `dev/kagent/up-0.10.sh` (kagent 0.10, an agent is a plain Deployment) or `dev/kagent/up.sh` (kagent 1.x on Agent Substrate) made, and publishes it on the loopback with no edge and no web; `dev/kagent/` holds the pins (`UPSTREAM`, a section per version: charts by version and digest), the values, the manifests and the scripted model's mappings (`dev/kagent/wiremock`), and `dev/kagent/check.sh` the checks that need no cluster (`dev/README.md` "kagent"); the named volume `orchestrator-artifacts` (the files agents hand over, ADR 0032; every orchestrator role mounts it); `rustfs`, an S3-compatible store pinned by tag and digest, in the profile `s3` with `rustfs-bucket`, a one-shot that creates the bucket `orch-test` (`docker compose --profile s3 run --rm rustfs-bucket`), for the S3 artifact store's tests (`ORCH_TEST_S3_URL=http://127.0.0.1:9000`; ADR 0032 amended 2026-10-09; CI's `orchestrator.yml` runs its own as a service); `mock-registry`, a WireMock stand-in for the platform's agent registry (`agent-registry/v1`, the orchestrator reads it live: `AGENT_REGISTRY_URL`), `dev/wiremock/registry/`; and two agents that are only a folder each, `chat` and `researcher` (`dev/agents/<id>/agent/`, served by `adam-agent` from the coder's image, the researcher's `mcp.json` naming the mock web search; their instructions say replies render as Markdown and what the person sees, and `max_output_tokens` is 8192) on a scripted `mock-model` (`dev/wiremock/model/`, whose scripts have SSE twins because the agents stream, and which also plays `mock-title`, the model the orchestrator asks for thread titles) and one `agents-postgres`: adding a fourth is a folder and a dozen lines, `dev/README.md` "Add a fourth agent by writing a folder"); opt-in profiles `split` (two workers beside a control plane), `smee` (smee-client behind a Caddy that passes only `/webhooks/github`; smee.io is a third party) and `local-agent` (the orchestrator built with `agent-local`). `compose.live.yaml` is an override (real model and GitHub from `.env`, `dev/agents.live.yaml`; Compose v2.24.4+). Scenario scripts, one per scenario, each asserting the chain: the families are below, and every assertion is in [`.agents/docs/scenarios.md`](.agents/docs/scenarios.md) |
| `deploy/chart/`, `deploy/keycloak/` | The Helm chart of a real deployment (ADR 0041): orchestrator (one process, role `all`), web, oauth2-proxy, a Caddy edge behind a Traefik `Ingress`, CNPG databases, the `chat` agent, off by default the browser agent (`browser.enabled`, ADR 0057), the artifacts in S3 (`orchestrator.artifacts.store: s3`, optionally on a RustFS of the release, `rustfs.enabled`) and continuous backups of the database to S3 by the barman-cloud plugin (`backup.enabled`, issue #151, ADR 0041 amended 2026-10-17; retention at most 28 days, six-field cron, a restore into a new cluster `deploy/chart/examples/restore-cluster.yaml`, a lost cluster replaced by `restore-cutover.yaml` under a new `backup.serverName`; `docs/tester-note.md` is a draft for the owner; proven on renders and CRD schemas, and by `backup-e2e.yml` (`deploy/chart/tests/backup-e2e/`: the chart's own database objects with the plugin, cert-manager and a RustFS on kind, a base backup and WAL in the bucket, and `restore-cluster.yaml` as written returning the seeded thread), which passed in CI (run 39008626108 at `0e017d3`, *verified 2026-10-17* in its log); not on netcup), the database scaled out (`database.instances`, `database.resources` and, off by default, `database.pooler.*`: a CloudNativePG `Pooler`, PgBouncer in transaction mode with `max_prepared_statements`, for the orchestrator's `database.url`, while `database.directUrl` stays on the cluster's `-rw` Service for the migrations and the `LISTEN`; the Deployment composes both URLs from the CNPG app Secret's `username`, `password` and `dbname`, so no ConfigMap holds a secret; the agents' databases are never pooled; issue #290, `deploy/chart/README.md` "Scaling the database"; proven on renders, the vendored `Pooler` schema and `pooler-e2e.yml` (`deploy/chart/tests/pooler-e2e/`: kind, CNPG, the pinned orchestrator image, sessions told apart by address), *verified 2026-11-27* (passed on `main`: run 45838381839, job 139973196435, at `e501f2c`) and needing an `orchestrator.image.tag` at or after the commit that has `directUrl`), every secret an `ExternalSecret` on `ssegning-aws` (AWS SM `prod/another-agentic/env`); the coder is adam-rs's chart, named by its card URL. `server.environment: production`, `auth.mode: jwt` and `defaultRole: null` are in the template, not values; `templates/_validate.tpl` refuses the rest; `tests/render-check.sh` asserts the render (no secret value, images pinned); `bump-tag.sh` is what the bump jobs of `orchestrator.yml` and `web.yml` run on `main`; on a `v*` tag `release.yml` copies by digest the `sha-<7>` images `main` built for the tag's tree to `X.Y.Z` and `X.Y` (never `latest`), signs and attests them, and publishes the chart at `X.Y.Z` as OCI, pinned by `release-pin.sh` in a copy only (ADR 0106; `tools/release-source.sh`, `tools/check-release-version.sh`); `web.yml` builds the image with `NEXT_PUBLIC_SIGN_IN_PATH=/oauth2/start`; off by default a per-client-address limit at the Ingress (`ingress.rateLimit`, a Traefik `RateLimit` middleware named on the chart's own Ingress, issue #284; on renders and refusals, and `ratelimit-e2e.yml` (`deploy/chart/tests/ratelimit-e2e/`: a real Traefik on kind), *verified 2026-11-27* (passed on `main`: run 45639270193, job 139293066602, at `76afeb3`); open question 51 is whether netcup's ingress gives the right address); CI is `deploy.yml`. Start at `deploy/chart/README.md`. `deploy/keycloak/` is the realm's client, roles and groups as exports without secrets |
| `apps/tauri/` | The desktop app (ADR 0047): the web's static export (`web/README.md` "Static export") in a Tauri 2 window, its own Cargo workspace (`src-tauri/`, not the orchestrator's); signs in as the public client `another-agentic-desktop` through the system browser and a loopback redirect, with the web's DPoP tokens in the webview's IndexedDB; CI is `desktop.yml` (an unsigned Linux bundle). Start at `apps/tauri/README.md` |
| `.agents/skills/`, `.agents/agents/`, `tools/agents/`, `.agents/docs/` | Repo skills (`.claude/skills/*`, `.goose/skills/*` and `.kiro/skills/*` are symlinks to them); development agents, one file each, linked or adapted into each tool by `tools/agents/sync.mjs`, which writes and checks them (see *Agents*); the agents' pages, one per subject at the same relative path as the page for people it pairs with (ADR 0113), not published since the site builds from `docs/` only — start with `invariants.md` and `scenarios.md` |

Scenario scripts, one per scenario, each asserting the chain end to end against the local stack; every assertion is in [`.agents/docs/scenarios.md`](.agents/docs/scenarios.md), the commands in `dev/README.md`:

- **Chat and agents** — `greeting`, `agents`, `choices`, `cards`, `tools`, `steer`, `mentions`, `browser`, `chat-browser`.
- **Usage, the ledger and the access tier** — `usage`, `usage-ledger`, `tier`, `tier-real`.
- **Child sessions and commands** — `child-sessions`, `commands`.
- **A thread** (title, description, fork, rail, search, prompts, delete, share) — `title`, `description`, `fork`, `rail`, `search`, `prompts`, `delete`, `share`.
- **Platform and access** — `registry`, `rbac`.
- **People's own MCP servers** — `user-tools`, `user-tools-relay`.
- **The window tools** — `windows`.
- **The coder** — `agent-folder`, `coder`, `workspace`, `artifact`, `kagent`.
- **Runners** — `e2e-all.sh`, `verify`, `verifier`, `ci`, `mcp`, `split`, `check-mocks`, `check-agent-mocks`, `export-thread`; CI runs them in `coder-e2e.yml`.

## Invariants — check every change against these ([amendments in full, and how to check each](.agents/docs/invariants.md))

1. **Protocols only (ADR 0007).** No dependency on an agent host, gateway product or host SDK; an agent is an A2A agent-card URL, a model an OpenAI-compatible endpoint named in the configuration (ADR 0005, ADR 0035). Amended by ADR 0015: `adam-host` is a git dependency, and a worker may host adam agents in-process behind the off-by-default feature `agent-local`; remote agents stay plain A2A.
2. **Host conveniences are optional extensions (ADR 0008).** Capability-detected from a standard protocol's extension mechanism, read live, never cached, fail closed, removable without breaking plain A2A.
3. **Stateless processes, one event log (ADR 0001).** Only the job ledger and event log (the chat) persist, in Postgres; twelve amendments widen what else is durable state beside the log, and they are in full on the agent page (ADR 0015, 0032, 0042, 0046, 0065, 0068, 0070, 0064, 0076, 0077, 0091, 0111).
4. **Verification over consensus (ADR 0002)** and **git is the artifact (ADR 0003).**
5. **The core is pure (orchestrator.md).** `transition(&state, &event)` has no I/O; protocols are closed enums (ADR 0004).
6. **Swappable implementations (ADR 0009).** Every infrastructure boundary is a trait in the `ports` crate, with a conformance testkit; implementations are separate crates; binaries are only compositions. No implementation types in trait signatures. Swapping happens at build time (features + config, or your own composition root) — not via runtime plugins.
7. **Naming:** this is the *orchestration layer*. "Harness" means an agent's internal framework in another-agentic-platform — don't reuse it here.
8. **Only `tokio::sync` (ADR 0115).** No `std::sync` lock, condition variable, barrier, `Once`, `OnceLock`, `LazyLock` or `mpsc`, no `parking_lot`, `once_cell::sync` or `lazy_static`, in code, tests, test kits or build scripts, and no `blocking_*` call; `Arc` and atomics stay. `orchestrator/clippy.toml` fails the build on each. Synchronous state is an `orch_cell::Cell`, async state a `tokio::sync::Mutex`, a static a `OnceCell`; the pure `core` crate has none (a `thread_local!` for its patterns).

## Skills

Skills live in `.agents/skills/` (symlinked into `.claude/skills/`, `.goose/skills/` and `.kiro/skills/`). Most are vendored from
`addyosmani/agent-skills`, `actionbook/rust-skills`, `leonardomso/rust-skills`, `docker/skills` and `vymalo/another-adam-rs` (the
skills its maintainers wrote for consumers: `adam-*`) and pinned in `skills-lock.json` — update them with the skills CLI, never by
hand-editing their files. Install with `-a claude-code -a goose -a kiro-cli` (a bare `-a claude-code` copies the files into
`.claude/skills/` instead of symlinking `.agents/skills/`); `skills update -p -y` may report success and change nothing, then diff
against a fresh clone and re-`add` the skills that differ.

**Precedence when they disagree:** this file's *Invariants* → the repo's own skills (`write-adr`, `bump-adam`) → `aa-*` → vendored
skills, adam-rs's `adam-*` first for anything about adam (e.g. `documentation-and-adrs` carries its own ADR template; ADRs
here use `write-adr`'s format and numbering). Start with `using-agent-skills` if unsure which applies.

| When you are… | Use |
|---|---|
| Starting any change; the gates, risk tiers and change records | **`aa-ssdlc`** (it routes to the other `aa-*` skills) |
| Recording, amending or superseding a decision | **`write-adr`** (repo skill); `documentation-and-adrs` only for the reasoning style |
| Bumping adam-rs / the coder pin | **`bump-adam`** (repo skill), starting from `adam-upgrade` |
| A folder agent; what an adam agent supports; hosting adam in-process; the coder image; an adam `Store` or `Notifier` | `dev/README.md` "Add a fourth agent by writing a folder", `adam-agent-folder`, `adam-a2a-extensions`, `adam-embed`, `adam-coder-deploy`, `adam-store-adapter` |
| A vague request; a spec; a decision hard to reverse; a claim about a library or product | `idea-refine`, `interview-me` (one question at a time), `spec-driven-development`, `planning-and-task-breakdown`, `doubt-driven-development`, `source-driven-development` (mark it *verified* with date + source) |
| A port, trait, protocol adapter or public API | `api-and-interface-design`; Rust side: `m04-zero-cost`, `m05-type-driven` |
| Implementing anything | `incremental-implementation` + `test-driven-development` |
| Rust: first stop for any question | `rust-router`, which dispatches to the `m01`…`m15` skills |
| Rust: borrow-checker, ownership, smart pointers, mutability, errors | `m01-ownership`, `m02-resource`, `m03-mutability`, `m06-error-handling`, `m13-domain-error` (house rule: `thiserror` in libraries, `anyhow` in binaries) |
| Rust: async, Postgres claims, dispatcher loops, the event model, crates and features | `m07-concurrency`, `m12-lifecycle`, `m09-domain`, `m11-ecosystem`, `rust-learner` (versions), `rust-deps-visualizer` |
| Rust: navigating or refactoring code; rules and anti-patterns; `unsafe` | `rust-code-navigator`, `rust-symbol-analyzer`, `rust-trait-explorer`, `rust-call-graph`, `rust-refactor-helper`, `rust-skills`, `coding-guidelines`, `m15-anti-pattern`, `unsafe-checker` |
| HTTP/SSE/A2A/MCP adapters (axum, reqwest) | `domain-web`, `security-and-hardening` (inbound auth is fail-closed) |
| Deploying; the chat surface; logs, metrics and throughput | `domain-cloud-native`, `shipping-and-launch`, `frontend-ui-engineering`, `browser-testing-with-devtools`, `observability-and-instrumentation`, `performance-optimization`, `m10-performance` |
| Something broke; the quality bar; CI; retiring an API | `debugging-and-error-recovery`, `constraint-driven-development`, `ci-cd-and-automation`, `deprecation-and-migration` |
| Before opening or merging a PR | `code-review-and-quality`, `code-simplification`, `git-workflow-and-versioning` |
| Editing this file or other agent context | `context-engineering` |

Not for direct use: `core-actionbook`, `core-agent-browser`, `core-dynamic-skills`, `core-fix-skill-docs` (internal helpers invoked
by other rust-skills workflows), `meta-cognition-parallel` (experimental), `rust-skill-creator`, `rust-daily`, `m14-mental-model`
(learning aids). Off-domain here: `domain-cli`, `domain-embedded`, `domain-fintech`, `domain-iot`, `domain-ml`.

## Agents

Development agents live in `.agents/agents/<name>.md`, one file each (ADR 0038); the body is the prompt. The frontmatter uses only
`name` (= the file name), `description`, `mode` (`primary`, `subagent` or `all`), `skills` (preloaded; name the rest in the body's
`## Skills`), and, for a restricted agent, `readonly`, `disallowedTools` and `permission`. Never use `tools`, `model` or `color`:
they break other tools. `node tools/agents/sync.mjs` writes everything below; never edit those by hand.

| Tool | Reads | How |
|---|---|---|
| Claude Code (also Cursor) | `.claude/agents/<name>.md` | symlink; main agent: `claude --agent lead` |
| OpenCode | `.opencode/agents/<name>.md` | symlink; `@reviewer`, Tab for primaries |
| Goose 1.34 or later | `.agents/agents/` itself | nothing to generate; `delegate` |
| Kiro CLI | `.kiro/agents/<name>.json` | generated; `prompt` is `file://` to the canonical file |
| Codex | `.codex/agents/<name>.toml` | generated pointer (not `lead`); the project must be trusted |
| Gemini CLI | `.gemini/agents/<name>.md` | generated pointer (not `lead`); acknowledge once |

Roster: `lead` (primary); `rust-implementer`, `web-implementer`, `stack-implementer`, `adam-integrator` and `docs-writer` (primary or delegated); `reviewer`, `verifier` and `researcher` (subagents).

## Writing docs

`docs/` is for people and is what the site publishes: the answer first, tables, Mermaid pairs, file names but no `path:line`.
`.agents/docs/` is for agents (procedures, evidence, the gates), at the same relative path, and the two link both ways (ADR 0113).
This file is the agents' index.

- **Decisions are ADRs.** New file `docs/decisions/NNNN-kebab-title.md` (next number), added to the README's Decisions table. Change a
  past decision by amending it with a dated status note, or superseding it with a new ADR — never silently rewriting it. Skill: `write-adr`.
- **Mark facts** as *verified* (with date and source) or *unverified*.
- **Screenshots are the web's own.** `pnpm screens` (in `web/`) writes `web/e2e/__screens__/<device>-<scheme>-<state>.png`; docs link those
  files (never copies), as a `<picture>` of the `-light-` and `-dark-` file, with alt text that says what the screen shows and a caption
  that says it comes from the web's mock server. Renaming a screen breaks the docs that embed it: `tools/docs-check` fails on it (it reads
  `![]()` and the `src` and `srcset` of HTML tags).
- **Processes are diagrams.** A Mermaid pair — `sequenceDiagram` for the interaction, `stateDiagram-v2` for the lifecycle — then prose.
- **Open questions are never deleted**: they move between Open / Closed / Moved in `docs/open-questions.md`.

## Code (when it starts)

Every crate under `orchestrator/crates/` and `orchestrator/bin/` has a `README.md` next to its `Cargo.toml` (and `readme = "README.md"`
in the manifest); update it in the same PR as any change to the crate's public API, environment variables or tests. `tools/docs-check`
fails when a crate has no README and checks its relative links; it cannot check accuracy, so review does.

Rust: `thiserror` in library crates, `anyhow` in binaries, no `f64` for time or money, `jiff` for time, `tokio-postgres` (pools and
connections through `orch-pg-connect`, migrations through `orch-pg-migrate`; no `sqlx`, which `tools/sqlx-out-check.sh` keeps out of the
lockfile) + `axum`. The `core` crate stays free of async and I/O so the compiler enforces purity.

## Commands

```sh
npm --prefix tools/docs-check ci          # once per clone
node tools/docs-check/check-docs.mjs      # every diagram parses, every relative link and image resolves, no conflict marker
npm --prefix tools/agui-conformance ci    # once per clone, for the next line
node tools/agui-conformance/check.mjs     # every AG-UI golden reads cleanly through the reference client
node tools/agents/sync.mjs                # after editing .agents/agents: writes the links and adapters
node tools/agents/sync.mjs --check        # (also in CI) every agent link and adapter matches .agents/agents
sh tools/check-private-names.sh           # (also in CI) no tracked file names a private repository or its org
sh deploy/chart/tests/render-check.sh     # needs helm: the chart's guarantees on its render and its refusals (also in CI, deploy.yml)
cargo deny --manifest-path orchestrator/Cargo.toml check   # licences, advisories, bans, sources (orchestrator/deny.toml; also in CI)
git config core.hooksPath .githooks       # once per clone: local Conventional Commits hook
```

## Commits

- Conventional Commits, enforced by `tools/commit-lint.sh` (local hook and CI): `<type>[(scope)][!]: <description>`, types `feat fix docs style refactor perf test build ci chore revert`; the PR title is validated too.

## Pull requests

- Work on a branch; open a PR against `main`. `gh` and `git push` need the interactive zsh profile for credentials: `zsh -i -c 'git push …'`.
- The body must follow `.github/PULL_REQUEST_TEMPLATE.md` (AI governance): Summary with a source-of-truth link, Intent, Scope, Verification
  with evidence, Risk, AI Usage Declaration, Reviewer Focus. The `AI Governance` check fails otherwise.
  Source: https://adorsys-gis.github.io/ai-governance/
- Checks: `AI Governance`, `Commit Lint`, `Docs`.

## Related repositories

- `vymalo/another-agentic-platform` — the agent platform (first-class, optional agent host).
- `vymalo/another-agentic-images` — toolchain images.
- `vymalo/another-adam-rs` — adam-coder, the default A2A coding agent; also the adam-rs library (see the pending ADR 0015).
