# Roadmap

This is the roadmap of another-agentic-system: the orchestrator, the chat and its web app, the deploy chart, the
compose stack and the releases. It says where this repository is going, what is left, and where you can help.
*Checked 2026-11-21; agent-team recounted 2026-11-27; per-repository gaps read 2026-11-28; releases, scenarios and milestone counts read 2026-12-09; the crate split 2026-12-10.*

The other repositories of the family keep their own roadmaps:
[another-adam-rs](https://github.com/vymalo/another-adam-rs/blob/main/ROADMAP.md),
[another-agentic-platform](https://github.com/vymalo/another-agentic-platform/blob/main/ROADMAP.md) and
[another-agentic-images](https://github.com/vymalo/another-agentic-images/blob/main/ROADMAP.md).
The ADRs this page names are listed in [arc42 section 9](docs/architecture/09-architecture-decisions.md).

The goal is a coder that an operator can offer to many people at once. In these repositories that needs four things.
Each is a milestone below:

- isolation between people (M1);
- a record and a limit of what each person uses (M2);
- a platform that holds the load (M4);
- data protection and trust (M5).

Running a service on these building blocks, and everything about it beyond the code, is the business of whoever runs
it. That part is not open source; it left this roadmap on 2026-11-15, and M3 keeps its number and nothing else.

## Where we are, honestly

- **The MVP is complete against its build order, and proven on mocks only.** Scripted models, WireMock agents, a mock
  GitHub, a mock sign-in. No live model, GitHub.com or live web page was used in any proof. Complete is not
  accepted: the owner, who judged the first build not ready on 2026-10-01, has not tried this state. See
  [`docs/vision.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/vision.md) and
  [`docs/mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md), in their last public version.
- **Nothing has been measured live.** No load test, no cost per person.
- **There is no launch date.** The order below is the order of dependencies, not a schedule.

## Progress

*Measured 2026-11-21.* "Done" means built and proven on mocks, scripted models, kind or CI. Nothing runs live yet. A
share is a count of merged items against the items of a plan, not effort. A row marked *estimate* is the maintainers'
judgement, with no count behind it.

| Goal or step | Progress | Basis |
|---|---|---|
| **LibreChat-grade** | 37% | 13 of the 35 slices of ADR 0067. The chat slices that are not about agents are paused |
| **Client-agnostic APIs** | about 25% (estimate) | The chat API is about 15%: 0 of the 8 gaps of [sys#336](https://github.com/vymalo/another-agentic-system/issues/336) are closed, and there is no reference client |
| **Layer 2 (R1)** | about 11% | 2.0 of the 18 must rows of [Layer 2](#layer-2-r1-chat-in-production): A2UI v1.0 is 7 of 7 slices ([sys#380](https://github.com/vymalo/another-agentic-system/issues/380), closed 2026-11-21), and the chat and browser agents run a current adam (one row). Agent-team is 0 of 9 slices ([sys#377](https://github.com/vymalo/another-agentic-system/issues/377)), with 3 begun on 2026-11-27; push 0 of 9 ([sys#384](https://github.com/vymalo/another-agentic-system/issues/384)). Exit criteria: 0 of 11 |

## What is missing, incomplete and long

*Read on 2026-11-28 from `main`.* Every repository builds and passes its own CI. **Nothing has run against a live
model, GitHub.com, a real identity provider or a real cluster.**

**Built and proven.** The log, dispatcher, A2A client, share, delete, usage ledger, secret stores and artifact stores.
Also the chart, backups on kind, and the 45 scenarios of `dev/e2e-all.sh` (the Coder E2E workflow ran them green on `main` on 2026-12-08). The
[features table](README.md#features) has every row. Since 2026-12-10 the application core is split into crates behind
narrow traits: `orch-authz`, `orch-workers`, `orch-user-tools` and `orch-schedules`, with no change in behaviour. The
tests run under nextest, and the pooler run is split in five ([crate view](docs/architecture/05-orchestrator-crates.md)).

| Missing: not started | What it is | Card |
|---|---|---|
| The agent knows who the person is, and a linked GitHub account | ADR 0064, accepted 2026-11-24 (extension `identity/v1`); slices 1 and 2 of 4 of sys#279 built: the account-links port, the closed key kind of the secret and pending stores, the permission `account.link`, the signed assertion, its keys route and the `person` configuration; no lease, link route or GitHub adapter yet | [sys#278](https://github.com/vymalo/another-agentic-system/issues/278), [#279](https://github.com/vymalo/another-agentic-system/issues/279) |
| A network tier per message | ADR 0062, accepted 2026-11-26; nothing built | ANR-1290 (the ADR) |
| A model endpoint per thread, for agents that do not sign their calls | ADR 0063; shape still proposed; nothing built | ANR-994 (the ADR) |
| The admin dashboard in the web | ADR 0045: only its first decision (who may use an agent) is built | no card yet |
| Temporary chats, tags, import, an artifacts panel, French; the components List, Stepper and Web view; trusted components | ADR 0067, ADR 0083; the chat slices not about agents are paused | [sys#335](https://github.com/vymalo/another-agentic-system/issues/335) |
| Schedules, projects, missions, an inspector, a terminal client, cold threads, regions | Decided or proposed, nothing built | [sys#342](https://github.com/vymalo/another-agentic-system/issues/342) (missions); [sys#402](https://github.com/vymalo/another-agentic-system/issues/402) to [#407](https://github.com/vymalo/another-agentic-system/issues/407) (M6 to M11) |

| Incomplete: started, or built but unproven | What proves it, or what has never run | Card |
|---|---|---|
| Sign-in and roles | `dev/rbac-e2e.sh` through the real oauth2-proxy, with a mock issuer; a real identity provider has never been used | [sys#294](https://github.com/vymalo/another-agentic-system/issues/294) |
| Limits per person before a run | Per-role limits and a messages-per-minute refusal only; the rest of the record is not built (ADR 0081) | [sys#282](https://github.com/vymalo/another-agentic-system/issues/282) |
| Signed prompts | Ports, a statement builder and a test signer; no signing app (ADR 0087) | [sys#294](https://github.com/vymalo/another-agentic-system/issues/294) |
| Agent-team | The core's ledger, log kinds, push, bindings, hand-off gate and presets API; web edits presets | [sys#377](https://github.com/vymalo/another-agentic-system/issues/377) |
| Push notifications | Intents (N1), ports (N2), stores (N3a) and Web Push (N4) are built; no routes | [sys#384](https://github.com/vymalo/another-agentic-system/issues/384) |
| Attachments; memory | Attachments: the server half, no control in the web. Memory: the core's types and rules only | [sys#335](https://github.com/vymalo/another-agentic-system/issues/335) |
| The orchestrator embedded in an application, on SQLite | The SQLite store and a killed application resuming, in CI; local agents and the target builds are not finished (E5) | [sys#382](https://github.com/vymalo/another-agentic-system/issues/382) |
| The SQL adapters keep their rules in the database | Slices P0 and P1 merged on 2026-11-27; the rest of ADR 0107 is open | ANR-1149 |
| Retention | Threads, inbox rows, watches, journals, files and orphans go after 90 days, and `retention_removed_total{class}` counts them (ADR 0094, R1 to R8) | [sys#157](https://github.com/vymalo/another-agentic-system/issues/157) |
| Releases | `release.yml` has run to success on tags: `v0.11.0` to `v0.13.0`, `v0.16.0` to `v0.18.0`, `v0.20.0` to `v0.24.0`, and `v0.30.0`, published 2026-12-08 with its images and chart. It failed on `v0.14.0`, `v0.15.0`, `v0.19.0`, `v0.25.0`, `v0.28.0` and `v0.29.0` (ADR 0106). Read from the releases and the workflow runs on 2026-12-09 | no card yet |
| Desktop and mobile apps | An unsigned Linux bundle is built in CI; the mobile release has not succeeded | no card yet |

**Needs more time.** The first live run needs a real model, GitHub.com, an identity provider and the owner trying it
([sys#202](https://github.com/vymalo/another-agentic-system/issues/202),
[#205](https://github.com/vymalo/another-agentic-system/issues/205)). The load test needs a real cluster and a named
first bottleneck.

## Production in two layers, then two releases

*Agreed with the owner on 2026-11-19.* A new feature is started when it is on a step's list; work already started
keeps going to its end, with no gate. There are no dates; the order is the order of dependencies. Layer 1, the model
gateway in production, is the deployment's own and needs no ticket here.

### Layer 2 (R1): chat in production

People sign in and chat on the web and the desktop, and answers stream. History follows them across devices, and the
orchestrator counts usage per person. Several agents work together in one chat (agent-team). A push tells the person
when a run waits for them or ends. What this repository must build for it:

- The chart runs the orchestrator without its own web and edge (new ticket).
- A person's token forwarded by that peer is accepted by configuration of `auth.jwt` alone.
- **The credential broker's first part** (sys#334 slice B1).
- **The injector**: Agent Router with Authorino in front (sys#334 S9). A spike comes first: that the added header
  reaches the model endpoint is *unverified*. The `chat` and `browser` agents
  reach the model endpoint only through Agent Router (sys#334 S10).
- **A model credential per run, held by no one but the vault** (new ticket, ADR first).
- The orchestrator shows the over-limit pause: a thread state and an AG-UI event with the typed reason (new ticket).
- The orchestrator's own model calls go through Agent Router with the person's credential
  ([sys#338](https://github.com/vymalo/another-agentic-system/issues/338) slice 4).
- A second client forks, edits and regenerates safely (sys#336 slices 1, 2).
- The chat contract cannot break silently: CI fails on an incompatible change to `orchestrator/schema/chat.cstack` or the
  AG-UI goldens without a version note (new ticket).
- Delete my account ([sys#294](https://github.com/vymalo/another-agentic-system/issues/294)).
- Backups that restore: one restore of a live database into a new cluster returns a seeded thread. They passed on kind
  and were never restored on a real deployment ([sys#151](https://github.com/vymalo/another-agentic-system/issues/151)).
- **Agent-team** (sys#377, ADR 0074), **A2UI v1.0** (sys#380, ADR 0075; built on mocks, 7 of 7 slices on 2026-11-21)
  and **push notifications** (sys#384, ADR 0077). All three hold this exit (the owner, 2026-11-19).

**Exit criteria**, measured on a real deployment with a real model:

1. For 7 days, the owner and at least 3 people outside the maintainers chat on it.
2. No model call is made without a person's credential, in the model endpoint's own record, and no agent holds a model key.
3. The person's usage record and the model endpoint's own record agree, call for call, 7 days running.
4. A person over their limit sees the pause, and the same run continues once the limit is lifted.
5. `dev/rbac-e2e.sh` passes against the deployment, and the restore drill has passed.
6. The human tests sys#202 and sys#205 pass on the deployment.
7. The orchestrator adds at most 1 s at p95 between a message accepted and the agent's first model request.
8. Agent-team's end-to-end is green, and one live hand-off between two agents, approved by a person, is recorded.
9. The owner tries the chat and accepts it (ADR 0037).
10. A2UI v1.0 is the only dialect: sys#380's proofs are green, and nothing writes or relays v0.9.1.
11. Push works: `dev/notify-e2e.sh` is green, and a real device receives one push with no word of the thread.

### R2 and R3

- **R2, agents on the person's computer.** This repository adds attachments: files and images in a message, at most
  10 MiB (sys#335 slice 10). It also builds **the orchestrator as a library** in an application, beside an in-process
  adam (ADR 0076; [sys#382](https://github.com/vymalo/another-agentic-system/issues/382) E2 to E6).
- **R3, agents in the cloud, safe for many people.** All of M1 and M4, and the abuse controls (sys#295). A run is
  refused before dispatch when the person is at their limit (sys#282). The coder goes from chat to a pull request, live
  (sys#203).

### Waits for a later release, or not planned

| Work | Verdict | Why |
|---|---|---|
| Missions, then federation ([sys#342](https://github.com/vymalo/another-agentic-system/issues/342)) | After R3 | They need cloud agents, limits and sys ADR 0064 first |
| Windows: browser frames, web and phone previews ([sys#339](https://github.com/vymalo/another-agentic-system/issues/339)) | After R3 | No release needs them |
| Memory, then its refinement ([sys#337](https://github.com/vymalo/another-agentic-system/issues/337)) | Memory after R2; refinement after R3 | Not needed to run R1 or R2 |
| The API gaps 3 to 8 and the reference client ([sys#336](https://github.com/vymalo/another-agentic-system/issues/336)) | Later | A person's own MCP servers are not in R1 |

Not planned: diagrams as a UI catalog component (sys#340), and search by meaning (sys#343), since word search is built.

## Milestones

M1 comes before M2. M4 and M5 run alongside and can start now. Launch needs all four. Each has an epic in this
repository, which holds the live list of its tickets. M6 to M11 are milestones of capability, not of launch.

| Milestone | Goal | Epic, and progress on 2026-12-09 |
|---|---|---|
| **M1: A coder that is safe for many people** | In production, one person's run cannot read, change or act on another person's work, or reach the coder's secrets | [sys#273](https://github.com/vymalo/another-agentic-system/issues/273), 5 of 13 tickets closed; here: sys#278 (agree ADR 0064), sys#279 (the person assertion and GitHub linking), sys#280 (prove the whole chain on mocks) |
| **M2: Usage and limits per person** | Know what each person uses, in model tokens and sandbox time, and refuse a run before it starts when the person is over their limit or has too many runs at once | [sys#274](https://github.com/vymalo/another-agentic-system/issues/274), 4 of 5 closed; left: [sys#282](https://github.com/vymalo/another-agentic-system/issues/282) |
| **M4: Scale and operations** | The databases, the dispatcher and the run pods hold about 200 runs at once at peak, and someone is told before they run out | [sys#276](https://github.com/vymalo/another-agentic-system/issues/276), 1 of 4 closed; sys#290, sys#291, sys#292 |
| **M5: Data protection and trust** | Let people delete their data, and keep a deployment that is open to many people from being abused | [sys#277](https://github.com/vymalo/another-agentic-system/issues/277); neither "Delete my account" (sys#294) nor the abuse controls (sys#295) is done |
| **M6 to M11** | Durable work primitives, sleep and wake, an inspector, agent conversations, sandboxed execution, operations | [sys#402](https://github.com/vymalo/another-agentic-system/issues/402) to [sys#407](https://github.com/vymalo/another-agentic-system/issues/407); M6 has 3 of 6 gaps ticked, M7 to M11 none |

## Good first issues

No good first issue is open in this repository today.

## Decisions waiting on the owner

Anyone may comment on these in the issue or the pull request. The owner decides.

- [sys#282](https://github.com/vymalo/another-agentic-system/issues/282) (M2): the limits that the check enforces.
- ADRs that were still proposed on 2026-10-18: 0037, 0042, 0043, 0047, 0059, 0060 and 0061. Arc42 section 9 gives
  their titles.

## How to help

1. **Pick an issue.** Start with a [good first issue](#good-first-issues) or a `help wanted` ticket of a milestone.
2. **Claim it** by commenting on the issue. If you stop, say so, so someone else can take it.
3. **Agree the approach first** on the large tickets, the security ones, and any marked "design first".
4. **Follow the [contributing guide](CONTRIBUTING.md).** AI-assisted work is welcome and is declared in the pull request.
5. **Report a security problem privately,** never in a public issue: [SECURITY.md](SECURITY.md).

## Keeping this current

The epics hold the live ticket lists, so this page does not repeat what they track. Change `ROADMAP.md` when a
milestone, an epic or the order changes. A pull request that finishes a milestone updates this file in the same pull
request.
