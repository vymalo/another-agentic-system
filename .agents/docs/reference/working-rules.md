# Working rules, commands and related repositories

For agents. The index is [`CLAUDE.md`](../../../CLAUDE.md), which moved the full text of its *Writing docs*, *Code*,
*Commands*, *Commits*, *Pull requests* and *Related repositories* sections here. It keeps the commit types, because
`cargo xtask check commit-lint` and the commit-lint workflow cite its *Commits* section. This page is not published: the site
builds from `docs/` only.

## Writing docs

`docs/` is for people and is what the site publishes: the answer first, tables, Mermaid pairs, file names but no `path:line`.
`.agents/docs/` is for agents (procedures, evidence, the gates), at the same relative path, and the two link both ways (ADR 0113).
This file is the agents' index.

- **Decisions are ADRs.** New ADR (next number) in the owner's private context repository, with a row in `docs/architecture/09-architecture-decisions.md`. Change a
  past decision by amending it with a dated status note, or superseding it with a new ADR — never silently rewriting it. Skill: `write-adr`.
- **Mark facts** as *verified* (with date and source) or *unverified*.
- **Screenshots are the web's own.** `pnpm screens` (in `web/`) writes `web/e2e/__screens__/<device>-<scheme>-<state>.png`; docs link those
  files (never copies), as a `<picture>` of the `-light-` and `-dark-` file, with alt text that says what the screen shows and a caption
  that says it comes from the web's mock server. Renaming a screen breaks the docs that embed it: `tools/docs-check` fails on it (it reads
  `![]()` and the `src` and `srcset` of HTML tags).
- **Processes are diagrams.** A Mermaid pair — `sequenceDiagram` for the interaction, `stateDiagram-v2` for the lifecycle — then prose.
- **Open questions are never deleted**: they move between Open / Closed / Moved on the open-questions page of the owner's private context repository.

## Code (when it starts)

Every crate under `orchestrator/crates/` and `orchestrator/bin/` has a `README.md` next to its `Cargo.toml` (and `readme = "README.md"`
in the manifest); update it in the same PR as any change to the crate's public API, environment variables or tests. `tools/docs-check`
fails when a crate has no README and checks its relative links; it cannot check accuracy, so review does.

Rust: `thiserror` in library crates, `anyhow` in binaries, no `f64` for time or money, `jiff` for time, `tokio-postgres` + `axum`. Pools and
connections go through `orch-pg-connect` and migrations through `orch-pg-migrate`. There is no `sqlx`: `cargo xtask check sqlx-out` keeps it out of the
lockfile. The `core` crate stays free of async and I/O so the compiler enforces purity.

## Commands

Checks and tools are `cargo xtask <group> <job>` commands, run from the repository root. The alias in `.cargo/config.toml` points at
`tools/xtask`, a small Cargo workspace of its own that builds in seconds and never builds the orchestrator. `cargo xtask --help` lists the
groups and `cargo xtask <group> --help` the jobs of one. A new check is a variant of its group's `Cmd` enum in `tools/xtask/src/<group>.rs`.
A long one gets its own file in the group's folder. Write its unit test first. A workflow only installs tools and calls
`cargo xtask`. A job with no Rust toolchain gets one from `.github/actions/xtask`, which builds xtask before any other step.

A bash script is the exception. `tools/xtask/shell.allow` lists the `.sh` files that still exist. `cargo xtask check no-shell` fails on a
script it does not list and on a listed script that is gone, so the list only shrinks. Never add a line. Port a script, delete it and its
line, and update every caller, in one commit.

```sh
cargo xtask check no-shell                # (also in CI) no bash script that tools/xtask/shell.allow does not list
cargo xtask check commit-lint --message "<subject>"   # the local hook and the Commit Lint workflow run it: a Conventional Commit subject
cargo xtask check sqlx-out                # (also in CI) no sqlx package in orchestrator/Cargo.lock
cargo xtask check projection-digests origin/main   # (also in CI) a pinned digest line changes only with the projection's version
cargo xtask check schema-compat origin/main [--title T]   # (also in CI) a removed or changed schema or AG-UI golden field needs a `BREAKING CHANGE:` footer or a `!`
cargo xtask check release-version [X.Y.Z] # (also in CI) every release-please version file is listed and marked, and is X.Y.Z when given
cargo xtask ci docs-prose [BASE]          # (also in CI) the agent guide is in budget and the Markdown a change touched is plain, read against BASE (default origin/main)
cargo xtask ci compose-project            # (also in CI, compose.yml; needs docker) two checkouts get two compose project names
cargo xtask ci release-source WORKFLOW COMMIT   # (also in CI, release.yml and the bump jobs) the full SHA of the newest commit at or before COMMIT that changed the workflow's on.push.paths
cargo xtask ci wait-for-image WORKFLOW IMAGE COMMIT [SECONDS]   # (also in CI, release.yml; needs docker buildx, gh, GITHUB_REPOSITORY) waits for IMAGE:sha-<7> and prints its digest
cargo xtask chart bump-tag FILE COMPONENT sha-<7>   # (also in CI, the bump jobs) set COMPONENT.image.tag (orchestrator, web or webSearch) in a values file; exit 2 for input it refuses
cargo xtask chart release-pin FILE X.Y.Z ORCH_DIGEST WEB_DIGEST   # (also in CI, release.yml) pin the two images of a COPY of the chart by version and digest; refuses the file git tracks
cargo xtask ci changes                    # (also in CI, the `changes` job of five workflows) which areas EVENT, BASE and HEAD change; writes $GITHUB_OUTPUT; fails open
cargo xtask ci embed-targets TARGET       # (also in CI, orchestrator.yml) builds the embedded set as staticlibs for TARGET and reports their sizes; Android needs ANDROID_NDK_HOME
cargo xtask check embedded-deps [CRATE [FEATURES]]   # (also in CI) the embedded build's normal tree holds no axum, sqlx, hyper or Postgres crate and one libsqlite3-sys
cargo xtask cluster kagent-up [1.x|0.10]  # (also in CI, kagent-e2e.yml; needs docker, kind, kubectl, helm) a kind cluster with kagent and the agent `kagent/hello`; KAGENT_DIAG=0 turns the diagnostics off
cargo xtask cluster kagent-down           # (also in CI) deletes that cluster (KAGENT_VERSION=1.x or 0.10)
cargo xtask cluster platform-up|platform-down   # (also in CI, platform-e2e.yml; needs docker, kind, kubectl, helm and curl) a kind cluster with the Platform API that `pnpm test:e2e:platform` drives; PLATFORM_CHARTS names a folder of other charts
cargo xtask cluster kagent-check          # (also in CI, kagent-e2e.yml; needs helm, jq, python3 with PyYAML and jsonschema) the charts, pins and manifests of dev/kagent, with no cluster
cargo xtask cluster spike-up | spike | spike-down   # (also in CI, agent-router-spike.yml) the Agent Router spike's kind cluster, its proof and its removal; UPSTREAM_FILE and BRIDGE=1 as in dev/agent-router-spike/README.md
cargo xtask cluster spike-bridge          # (also in CI, injector-bridge.yml) the chart's injector objects in the bridge mode on that cluster, called the way adam calls them
cargo xtask cluster backup-e2e | pooler-e2e | ratelimit-e2e [render]   # (also in CI, the workflow of the same name) the chart's backups, pooler or rate limit on the current kind cluster, which must be a throwaway one; render needs only helm
cargo xtask ci dashboards                 # (also in CI, deploy.yml; needs python3) regenerates deploy/dashboards from tools/dashboards/*.py
cargo xtask ci compose-diag snapshot LABEL|health|print   # (CI, coder-e2e.yml; needs docker) saves and prints the compose logs and health; never fails
cargo test --manifest-path tools/xtask/Cargo.toml   # the xtask crate's own tests
npm --prefix tools/docs-check ci          # once per clone
node tools/docs-check/check-docs.mjs      # every diagram parses, every relative link and image resolves, no conflict marker
npm --prefix tools/agui-conformance ci    # once per clone, for the next line
node tools/agui-conformance/check.mjs     # every AG-UI golden reads cleanly through the reference client
node tools/agents/sync.mjs                # after editing .agents/agents: writes the links and adapters
node tools/agents/sync.mjs --check        # (also in CI) every agent link and adapter matches .agents/agents
cargo xtask ci scan-image IMAGE.tar|REF   # (also in CI, before each image is pushed; needs curl on Linux) Trivy 0.70.0: a fixable HIGH or CRITICAL finding exits 1
cargo xtask check private-names          # (also in CI) no tracked file names a private repository or its org
cargo xtask chart render-check     # needs helm: the chart's guarantees on its render and its refusals (also in CI, deploy.yml); name a section to run one, `UPDATE_GOLDEN=1` rewrites its goldens
cargo deny --manifest-path orchestrator/Cargo.toml check   # licences, advisories, bans, sources (orchestrator/deny.toml; also in CI)
ORCH_BIN=PATH cargo xtask check dev-config orchestrator   # (also in CI, orchestrator.yml) `orchestrator --check` on dev/orchestrator.yaml; exit 77 without the binary
cargo xtask check dev-config browser-auth|provisioner   # (also in CI, compose.yml) the derived dev file is dev/orchestrator.yaml plus its marked blocks
cargo xtask check vendored                 # (also in CI, coder-e2e.yml; needs curl, jq and the network) dev/coder equals another-adam-rs at the pinned commit, and compose.yaml pins its image
cargo xtask check mocks [URL...]           # (also in CI, compose.yml; needs curl, jq and the running mocks) every scenario of the WireMock stand-in agents answers as documented
cargo xtask check ports [--profile NAME] [--suggest] [FILE...]   # every host port of compose.yaml is free; --suggest prints VAR=free-port lines
ORCH_BIN=PATH cargo xtask chart config-check   # (also in CI, orchestrator.yml; needs helm) the default render and each feature render (links.github on memory, postgres, redis, redis with a CA ConfigMap; links.github with `person`; see `CASES` in `tools/xtask/src/chart/config_check.rs`) pass `--check`
cargo xtask chart print-config VALUES docker|bin TARGET [job]   # (also in CI, deploy.yml; needs helm) `--print-config` on the rendered configuration; passes on the exit code
cargo xtask chart golden chat|db|injector|internal < RENDER   # the documents one golden of deploy/chart/tests/golden holds (`cargo xtask chart render-check`)
cargo xtask ci keycloak-import-check      # (also in CI, deploy.yml; needs curl, jq and a Keycloak at KC_URL) imports every export of deploy/keycloak
cargo xtask ci web-image-smoke IMAGE      # (also in CI, web.yml; needs docker and curl) the web image serves the export with its headers
cargo xtask ci upload-e2e                 # (also in CI, coder-e2e.yml; needs curl, jq and the stack of dev/compose.upload.yaml) a large file goes by reference to RustFS
cargo xtask ci screens [check|write|update]   # (also in CI, web.yml and update-screens.yml; needs docker) the committed screenshots, drawn in the image
cargo xtask dev try-thread TEXT...        # (needs curl, jq and a running stack) one chat thread over AG-UI, its events printed; variables in `tools/xtask/src/dev/try_thread.rs`
cargo xtask dev ci-webhook --sha SHA ...   # (needs curl, jq, openssl and a running stack) play CI: one signed report to /webhooks/*; --help lists the options
cargo xtask dev stack-isolation            # (also in CI, compose.yml; needs Docker Compose v2) two compose projects keep their own volumes
cargo xtask dev load                      # (needs node 22 and the dev stack) the load test, dev/load/load.mjs
cargo xtask dev system-orch               # (also in CI, system.yml, started by Playwright) becomes $ORCH_BIN, pid and log under web/e2e-system/.run
cargo xtask desktop homebrew-smoke        # (also in CI, homebrew-smoke.yml; needs brew and node; installs the app) reads VERSION and the four *_SHA
cargo xtask ci apt-sources                # drops the runner image's packages.microsoft.com apt source (needs sudo); CI calls it before every apt-get and `playwright install --with-deps`
(cd orchestrator && cargo nextest run --workspace --locked --profile ci)   # what the `test` job of orchestrator.yml runs (cargo install cargo-nextest --locked); needs the services of that job for the database, S3 and OpenBao cases
(cd orchestrator && cargo test --doc --workspace --locked)                 # doctests: nextest does not run them, so CI has a step for them
git config core.hooksPath .githooks       # once per clone: local Conventional Commits hook
```

`orchestrator.yml` runs the workspace tests with cargo-nextest (profile `ci` in `orchestrator/.config/nextest.toml`: no retries, every failure reported). nextest starts one process per test. A test that must not run beside another goes in a nextest test group of one thread, in that file. Today that is the `the_sessions_mock_*` cases of `orch-e2e`. The `pooler` job runs as five legs in parallel. Four each run a quarter of `orch-e2e` (`--partition count:N/4`). The fifth, `rest`, runs the other pooler suites with `cargo test`. Each leg starts its own Postgres and PgBouncer.

## Commits

- Conventional Commits, enforced by `cargo xtask check commit-lint` (local hook and CI): `<type>[(scope)][!]: <description>`, types `feat fix docs style refactor perf test build ci chore revert`; the PR title is validated too.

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
