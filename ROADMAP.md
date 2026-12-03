# Roadmap to launch

The front door for all four repositories of the another-agentic family: where the project is going, what is left,
and where you can help. *Checked 2026-11-21; agent-team recounted 2026-11-27; per-repository gaps read 2026-11-28.*

## What this is

Four repositories make one product. Each name below is short for the repository in the same row.

| Short name | Repository | Role |
|---|---|---|
| **sys** | [another-agentic-system](https://github.com/vymalo/another-agentic-system) | The orchestrator (Rust, one Postgres event log) and the chat surface (Next.js). It also holds this roadmap and the epics. |
| **adam** | [another-adam-rs](https://github.com/vymalo/another-adam-rs) | The durable agent framework, and the coder: an agent that takes a coding task to a verified pull request. |
| **plat** | [another-agentic-platform](https://github.com/vymalo/another-agentic-platform) | The Kubernetes operator and the Platform API that run agents as services. |
| **img** | [another-agentic-images](https://github.com/vymalo/another-agentic-images) | The toolchain container images that agents work in. |

The goal is a coder that an operator can offer to many people at once. In these repositories that needs four things,
and each is a milestone below. They are isolation between people (M1) and a record and a limit of what each person
uses (M2). They are also a platform that holds the load (M4), and data protection and trust (M5). Six further milestones, M6 to M11, take
their goals from the feature list of a durable-actor platform ([below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/ROADMAP.md#milestones-from-rivets-feature-list)).

Running a service on these building blocks, and everything about it beyond the code, is the business of whoever runs
it. That part is not open source; it left this roadmap on 2026-11-15, and M3 keeps its number and nothing else.

**adam-rs is the coder** (the owner, 2026-11-19). OpenCode is no longer used, except as the baseline the benchmark
measures adam against.

## Where we are, honestly

- **The MVP is complete against its build order, and proven on mocks only.** Scripted models, WireMock agents, a mock
  GitHub, a mock sign-in. No live model, GitHub.com or live web page was used in any proof. Complete is not
  accepted: the owner, who judged the first build not ready on 2026-10-01, has not tried this state. See
  [`docs/vision.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/vision.md) and [`docs/mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md).
- **The first isolation step is merged:** [adam#117](https://github.com/vymalo/another-adam-rs/pull/117) makes a run pod
  see only its own run (adam ADR 0041). Its known limits are the first tickets of M1.
- **Nothing has been measured live.** No load test, no cost per person.
- **There is no launch date.** The order below is the order of dependencies, not a schedule.

## Next

1. Finish the open work that needs no cluster: agent-team's web and push notifications (sys#377, sys#384), `v0.10.0`'s release run, release channels R1 (plat#198).
2. Run the first live loop: one real model, GitHub.com and an identity provider through the chat. Then run the coder to a pull request (sys#202, sys#203, sys#205).
3. Get a real cluster, and prove on it: the chain, gVisor on a real node (plat#54), a restore (sys#151), then the load test (sys#290).
4. Build M1's cross-repository pieces in order: ADR 0064 (sys#278), the coder's access check, no key in run pods (adam#119).
5. Then scale to zero end to end (ANR-1068, ANR-1200) and release channels R2 to R4.

## Every open ticket, by step

*Read on 2026-11-19: 99 open issues across the four repositories; 96 on 2026-11-21, after the closings in the last row.* Each ticket is in one row, at its earliest step; an
epic that spans steps says the rest in its note. The epics and their tickets stay the live lists.

| Step | Tickets | Note |
|---|---|---|
| **Layer 1** | none | the gateway and the sign-in are the deployment's own |
| **Layer 2 (R1)** | epics sys#334 (B1, S8 to S10), sys#336 (slices 1, 2), sys#338 (slice 4), sys#377, sys#384; sys#294, sys#151, sys#149; the human tests sys#202, sys#205, sys#204 and adam#102, re-run on the new deployment; the milestone epics sys#274, sys#276, sys#277 for their layer 2 parts | the musts of [Layer 2](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/ROADMAP.md#layer-2-r1-chat-in-production) |
| **Now, no gate** | sys#380 (A2UI v1.0, starts now); sys#389 and sys#390 (the benchmark, before smoke test 4); the started and exempt epics sys#332, sys#333, sys#335 (its slices about agents), sys#344, sys#345, sys#359, sys#387; of sys#359, sys#361, sys#362, sys#368, sys#369, sys#370, sys#371, sys#373, sys#374; the good first issues sys#297, adam#129, plat#37, img#13 | [Work that keeps going](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/ROADMAP.md#work-that-keeps-going-with-no-release-gate) |
| **R2** | sys#382 (E2 to E6; E1 may land earlier) | most of R2's musts are adam ADR 0047's slices under sys#387 |
| **R3** | sys#273, sys#278, sys#279, adam#121, sys#280, adam#122, adam#123, adam#119, plat#54 (M1); sys#282 and sys#170 (limits before a run); sys#291, sys#292, adam#127 (M4); sys#295 (M5); sys#341 (step 1); sys#363, sys#364, sys#367 (only if the load test asks); sys#203 (the coder from chat to a pull request, live) | the musts of [R3](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/ROADMAP.md#r3-agents-in-the-cloud-safe-for-many-people) |
| **Later** | sys#337, sys#339, sys#342, sys#144, sys#155, sys#157, sys#208 | [Waits for a later release](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/ROADMAP.md#waits-for-a-later-release-or-not-planned) |
| **Closed** (were proposed to close; all closed by 2026-11-21) | done: sys#360 (adam#201), sys#365 (adam#206), adam#52, adam#53, adam#54 (after a check); dropped or cut: sys#366, sys#340, sys#343, the post-MVP epic sys#146 with sys#160 to sys#169 and sys#171 (sys#170 moves to R3); superseded: sys#162 (by sys#384), sys#167 (by sys#359), sys#145 (by M5, sys#277), sys#159 (a fresh deployment keys people by `sub` by configuration), sys#222 to sys#226 (by the A2UI v1.0 cutover, sys#380); the first test deployment, which is down: sys#143, sys#148, sys#158, sys#206, sys#207, sys#209, adam#101 | read from the issues on 2026-11-21: every ticket named in the row is closed |

## Good first issues

Small, outside any epic, and explained in the issue. Each also carries `help wanted`.

| Issue | Repo | Size | What it takes |
|---|---|---|---|
| [The coder reads a repository's package.json without following links](https://github.com/vymalo/another-adam-rs/issues/128) | adam | S | Rust. Use `safe_fs` and add a test |
| [Move GitHub Actions off Node 20](https://github.com/vymalo/another-adam-rs/issues/129) | adam | S | Update the `actions/*` majors |
| [Move GitHub Actions off Node 20](https://github.com/vymalo/another-agentic-system/issues/297) | sys | S | The same, in this repository |
| [Move GitHub Actions off Node 20](https://github.com/vymalo/another-agentic-platform/issues/37) | plat | S | The same, in this repository |
| [Move GitHub Actions off Node 20](https://github.com/vymalo/another-agentic-images/issues/13) | img | S | The same, in this repository |

## Decisions waiting on the owner

Anyone may comment on these in the issue or the pull request. The owner decides.

**Tickets labelled `owner-decision`**

| Ticket | Milestone | What is to decide |
|---|---|---|
| [adam#119](https://github.com/vymalo/another-adam-rs/issues/119) | M1 | Build adam ADR 0038: no model key in run pods |
| [sys#278](https://github.com/vymalo/another-agentic-system/issues/278) | M1 | Agree sys ADR 0064: the person reaches the agent and links their GitHub |
| [adam#123](https://github.com/vymalo/another-adam-rs/issues/123) | M1 | The package cache: per person, or read-only in run pods |
| [plat#54](https://github.com/vymalo/another-agentic-platform/issues/54) | M1 | gVisor for run pods: run pods only at first, required when set, BuildKit and Podman refused with it until proven (plat P-040) |
| [sys#282](https://github.com/vymalo/another-agentic-system/issues/282) | M2 | The limits that the check enforces |

**Proposed decisions.** Their ADRs say *proposed*: the owner has not confirmed them. Status as written in each ADR on
2026-10-18.

| Decision | Where it stands |
|---|---|
| [sys ADR 0064](docs/architecture/09-architecture-decisions.md): the person reaches the agent and links their GitHub | Proposed 2026-10-18. Nothing is built. Fifteen decisions for the owner to confirm, and open questions 85 to 89 |
| [adam ADR 0041](https://github.com/vymalo/another-adam-rs/blob/main/docs/decisions/0041-a-run-pod-sees-only-its-own-run.md#decisions-for-the-owner-to-confirm): a run pod sees only its own run | Proposed, and built in [adam#117](https://github.com/vymalo/another-adam-rs/pull/117). Eight decisions for the owner to confirm, and [known limits](https://github.com/vymalo/another-adam-rs/blob/main/docs/decisions/0041-a-run-pod-sees-only-its-own-run.md#known-limits-not-built) that M1 closes |
| [plat §60a](https://github.com/vymalo/another-agentic-platform/blob/main/docs/architecture/10-control-plane-and-crds.md#60a-admin-dashboard-v0): the admin dashboard v0 | Each slice lists its decisions "for the owner to confirm" in the section. They are not copied here |
| [sys ADR 0037](docs/architecture/09-architecture-decisions.md): the MVP is complete against its build order | Proposed until the owner has tried the stack and agrees |
| [sys ADR 0042](docs/architecture/09-architecture-decisions.md): the thread list is the owner's | Proposed. Built on mocks, with drag and drop outstanding |
| [sys ADR 0043](docs/architecture/09-architecture-decisions.md): deleting a thread erases it | Proposed. Built on mocks, backend and web |
| [sys ADR 0047](docs/architecture/09-architecture-decisions.md): one UI for web, desktop and mobile | The direction is accepted. The rest is proposed. Token storage on the desktop is the owner's to confirm |
| [sys ADR 0059](docs/architecture/09-architecture-decisions.md): a thread opens at its end | Proposed and built. The owner has not tried it |
| [sys ADR 0060](docs/architecture/09-architecture-decisions.md): a bounded copy of recent threads on the client | Proposed. Design only |
| [sys ADR 0061](docs/architecture/09-architecture-decisions.md): the access tier | Proposed. The orchestrator and the web are built against mocks |
| [sys ADR 0062](docs/architecture/09-architecture-decisions.md): the network tier | Accepted 2026-11-26, with two amendments. Nothing is built |
| [sys ADR 0063](docs/architecture/09-architecture-decisions.md): a model endpoint per thread | Kept 2026-11-26 for agents that are not adam and do not sign their calls (shape still proposed). Nothing is built |

## How to help

1. **Pick an issue.** Start with a [good first issue](#good-first-issues) or a `help wanted` ticket of a milestone.
   The "Who and when" column says what an issue needs first.
2. **Claim it** by commenting on the issue. One person per ticket at a time. If you stop, say so, so someone else can
   take it.
3. **Agree the approach first** on tickets that ask for it: the large ones, the security ones, and any marked
   "design first". Write the approach in the issue before you write code.
4. **Follow the repository's contributing guide:**
   [sys](CONTRIBUTING.md),
   [adam](https://github.com/vymalo/another-adam-rs/blob/main/CONTRIBUTING.md),
   [plat](https://github.com/vymalo/another-agentic-platform/blob/main/CONTRIBUTING.md),
   [img](https://github.com/vymalo/another-agentic-images/blob/main/CONTRIBUTING.md).
   Open a pull request against `main`. A maintainer merges it when CI is green. AI-assisted work is welcome and is
   declared in the pull request.
5. **Report a security problem privately,** never in a public issue: [SECURITY.md](SECURITY.md).

## Keeping this current

The epics hold the live ticket lists, so this page does not repeat what they track. Change `ROADMAP.md` when a
milestone, an epic or the order changes. A pull request that finishes a milestone updates this file in the same pull
request.

## The full description

The done work, the progress and the history of this roadmap are kept by the owner in a private context repository.
These sections of it are not on this page:

- Progress
- The goals
- The steps
- What is missing, incomplete and long, repository by repository
- sys: the orchestrator and the chat
- adam: the agent framework and the coder
- plat: the operator and the Platform API
- img: the toolchain images
- Production in two layers, then two releases
- Layer 1: the model gateway in production
- Layer 2 (R1): chat in production
- R2: agents on the person's computer
- R3: agents in the cloud, safe for many people
- Work that keeps going, with no release gate
- Waits for a later release, or not planned
- Three quality goals, alongside the milestones
- Tracks, one epic each
- How the work is organised
- How the milestones depend on each other
- M1: A coder that is safe for many people
- M2: Usage and limits per person
- M3: Not in these repositories
- M4: Scale and operations
- M5: Data protection and trust
- Milestones from Rivet's feature list
- M6: Durable work primitives
- M7: Sleep and wake
- M8: Inspector and developer tools
- M9: Agent conversations
- M10: Sandboxed execution
- M11: Operations
