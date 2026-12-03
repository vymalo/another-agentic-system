# Projects (v1): The fields of a project

This page is part of [Projects (v1)](../projects-v1.md).

## The fields of a project

[Vectors: `projects.json`](../examples/projects/projects.json)

| Member | Rule | Error |
|---|---|---|
| `id` | made by the server: `pr-` and 12 characters of `[a-z0-9]`; global; a path id of another form is a 400 `bad_request` | |
| `name` | 1 to `MAX_NAME` scalar values; no control character (U+0000 to U+001F, U+007F to U+009F), no bidirectional control or separator ([as a prompt's title](../prompts-v1.md#text-a-person-reads)); not starting or ending with U+0020, U+0009, U+000A or U+000D; **unique per owner and workspace** | 400 `bad_name`; 409 `name_taken` |
| `description` | 0 to `MAX_DESCRIPTION` scalar values (absent is empty); no control character except U+0009 and U+000A, no bidirectional control or separator | 400 `bad_description` |
| `workspaceId` | `^[A-Za-z0-9_.:-]{1,64}$`; **fixed**; the caller belongs to it, else 404 | 400 `bad_request`; 404; 422 `fixed_member` on a write |
| `home` | `cloud` or `local`; **fixed** (see [the home](#the-home)) | 400 `bad_request`; 422 `fixed_member` on a write |
| `repositories` | 0 to `MAX_REPOSITORIES` ([below](#a-repository)) | 400 `bad_repository` |
| `instructions` | 0 to `MAX_INSTRUCTIONS_BYTES` UTF-8 bytes (absent is empty); no control character except U+0009, U+000A and U+000D (so no U+0000) | 400 `bad_instructions` |
| `members` | `[]` for a local project; 0 to `MAX_MEMBERS` of `{email, role}` for a cloud one ([below](#the-members)) | 400 `bad_members`; 422 `local_project_members` |
| `tier` | `{default?, ceiling?}`, each one of `plan`, `edits`, `auto`, `bypass`; `default` not above `ceiling` ([below](#the-access-tier)) | 400 `bad_tier` |
| `defaultAgent` | an agent id of 1 to `MAX_ID` bytes the caller may invoke; absent is none | 400 `bad_request`; 422 `unknown_agent` |
| `modelServers` | 0 to `MAX_MODEL_SERVERS` distinct ids of the caller's model servers, in order ([below](#the-model-servers)) | 400 `bad_model_servers`; 422 `unknown_model_server` |
| `cleanup` | `{staleDays, mode}` ([below](#clean-up)); absent is `{7, "ask"}` | 400 `bad_cleanup` |
| `state` | `active` or `archived`; read only | |
| `owner` | the email of the person who made it (lower-cased); read only | |
| `own` | `true` for the owner; read only | |
| `revision`, `createdAt`, `updatedAt` | as a prompt's ([`prompts-v1.md`](../prompts-v1/the-routes-in-short.md#the-routes-in-short)): `revision` a string of decimal digits that grows with every write across all projects and is never given twice | |

A rule is tried in this order and **the first that fails is the error**: the shape (400 `bad_request`), then `name`, `description`, `repositories`
(each in order, a repository's members in the order of [its table](#a-repository)), `instructions`, `members`, `tier`, `defaultAgent` (422),
`modelServers`, `cleanup`.

### A repository

| Member | Rule | `at` on error |
|---|---|---|
| `name` | `^[a-z0-9][a-z0-9-]{0,31}$`; unique in the project (the alias a chat and an agent use) | `repositories.<i>.name` |
| `url` | **required for a cloud project, allowed for a local one**: an `https` URL with a host and a path and no user name or password, or an SSH form `<user>@<host>:<path>`; at most `MAX_URL` bytes | `repositories.<i>.url` |
| `path` | **required for a local project, refused for a cloud one**: a non-empty absolute path of at most `MAX_PATH` bytes, no U+0000 | `repositories.<i>.path` |
| `defaultBranch` | 1 to `MAX_BRANCH` bytes; no control character or space; none of `~ ^ : ? * [ \`; not starting with `-` or `/`; not ending with `/`, `.` or `.lock`; no `..`, `//` or `@{` (the refusals of `git check-ref-format` that matter here: *unverified* that this is all of them) | `repositories.<i>.defaultBranch` |
| `worktrees` | a boolean. `true`: each chat gets its own worktree and branch in every repository of the project. `false`: one shared checkout and one chat at a time. **Either in a cloud project and in a local one** (the owner's, row 15). It is the project's per-repository choice, not a default | `repositories.<i>.worktrees` |

A repository **outside the project** is not a member of this table. A chat may ask for one and **the person's yes** decides, each time (the owner's,
row 17); it is never added to the project by that yes. A **mirror** of a repository is not a field either: it is kept **per repository** in the
repository bank, not per project and not per person (the owner's, row 16).

### The members

`members` is a list of `{email, role}`. `email` is as a thread's `owner` is: an e-mail address, lower-cased by the server, at most `MAX_EMAIL` bytes;
**the owner is not in the list** and an address is named once, whatever its case. `role` is `member` (the only role in v1). **Who a member is allowed
to be** is the workspace's: an address that does not belong to the workspace is refused as `bad_members` at `members.<i>.email` (*proposed*; see
[Open](../../architecture/09-architecture-decisions.md), the invitation flow).

| Who | May |
|---|---|
| the owner | everything below, and change or archive the project |
| a member (cloud) | read the project, start a chat in it, **clean up a worktree** and be told what was cleaned (the owner's, row 19); change nothing of the project |
| anyone else | nothing: 404 |

**A local project has its owner only** (the owner's, row 19): `members` is `[]`, and any other value is 422 `local_project_members`. Whether other
people see that a local project exists is [Open](../../architecture/09-architecture-decisions.md).
**`admin` has no exception**: it reads and changes a project it does not own and is not in like anybody ([ADR 0039](../../architecture/09-architecture-decisions.md),
[`prompts-v1.md`](../prompts-v1.md)); *proposed*, to confirm.

### The access tier

`tier.ceiling` is the highest [access tier](../access-tier-v1.md) a message of a chat in the project may be sent under; `tier.default` is the tier a
message that names none is sent under. Tiers are ordered `plan` < `edits` < `auto` < `bypass`. The rules of [What a chat is run with](#what-a-chat-is-run-with)
read them. A project **grants no tier**: its ceiling only lowers what the person's role and the agent's card already allow, and never raises it.

### The model servers

`modelServers` is an **ordered list of ids** of model servers the caller holds (OpenAI-compatible servers a person adds, the owner's row 26). **The
project carries the ids and never a URL, a key or any credential**: an id that looks like a URL is 400 `bad_model_servers`. A project's chats use
them; a chat may name its own, and an agent may have its own ([the order](#what-a-chat-is-run-with)). **The object an id names is not defined by this
page** (see [Open](../../architecture/09-architecture-decisions.md)); the page fixes only that a server
is named by id and that the id is the caller's (else 422 `unknown_model_server`).

### Clean-up

`cleanup` is `{staleDays, mode}`. A worktree is **stale** when its pull request is merged or closed, **or its chat has been idle for `staleDays`
days** (`STALE_DAYS` = 7, the owner's, row 20; the first half is the plan's reading and is *unverified* as a rule of any agent). `mode` is `ask`
(**the default: ask the person first**, the owner's, row 20) or `auto` (**clean automatically when clean**: offered as a setting, the owner's, row 20;
that it is off by default is *proposed*). `staleDays` is an integer in `MIN_STALE_DAYS` to `MAX_STALE_DAYS` (a whole `7.0` is accepted, as in
[`prompts-v1.md`](../prompts-v1/the-variables.md#the-variables)). A worktree with uncommitted or unpushed work is **never removed silently**, whatever the mode. These
are the project's **policy**; the routes that list and clean worktrees are not in v1 ([Limitations](errors-and-which-wins.md#limitations-what-this-is-not)).

## The home

A project's home is fixed, as a thread's is ([ADR 0076](../../architecture/09-architecture-decisions.md), decision 6): a
deployment (`cloud`) or one application (`local`). The home's store holds the record, and nothing else writes it. **Another device may hold a copy to
read, never to write.** Moving a project between homes is not offered: the cloud copy of a local project is a new project (step 2 of the recipe).

[Diagram: a local project on a computer that is offline.]

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the home
  [*] --> OnHome: the application holds the project
  OnHome --> Copy: another client of the same person reads it
  Copy --> Copy: its computer is offline: the last copy, read only
  Copy --> OnHome: the computer is back
```

**A local project with its computer offline shows the last copy, read only** (the owner's, row 18): a client keeps what it last read, says it is a
copy and **offers no write**. The server of a deployment never answers a write for a project whose `home` is `local`.

## What a chat is run with

[Vectors: `resolution.json`](../examples/projects/resolution.json)

A chat of a project starts from the project's values. Each rule below is a function of the values given; the vectors give them.

1. **The model server:** the **chat's**, then the **project's**, then the **agent's** (the owner's, row 26). The project's layer is its list's
   **first** id (*proposed*; see [Open](../../architecture/09-architecture-decisions.md)). A chat with no project has no project layer.
   This chooses a *server*. A model **alias** a person picks ([`model-pick-v1.md`](../model-pick-v1.md)) is a different choice, the agent's.
2. **The instructions:** the project's `instructions` are read **first**, then each repository's own `AGENTS.md` (else `CLAUDE.md`), in the
   project's order of repositories. The project's text grants no tool and no tier, as a repository's file does not ([adam-rs ADR 0044](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0044-paged-tools-a-stable-prompt-prefix-a-plan-skills-commands-and-project-context.md),
   decision 10: *unverified* here, not re-read on 2026-11-24). **How the text reaches the agent** (A2A metadata or the agent's folder) is *unverified* and
   [Open](../../architecture/09-architecture-decisions.md).
3. **The access tier** of a message:
   - the **ceiling** is the lowest of the role's cap (`maxTier`, [`access-tier-v1.md`](../access-tier-v1.md)) and `tier.ceiling`; absent means no cap;
   - a message that **names a tier** above the role's cap is refused as before; **then** one above `tier.ceiling` is **422 `tier_above_project`**
     (the role's error wins when both apply);
   - a message that **names none** is sent under `tier.default` lowered to the ceiling; with no `tier.default` and a ceiling, under the ceiling; with
     neither, as [ADR 0061](../../architecture/09-architecture-decisions.md) says today (nothing named for a
     person with no cap). The agent's live card still decides what it honours.
4. **The agent:** the agent the message or a mention names, else the project's `defaultAgent`, else the deployment's default agent.

## The chat and its project

A thread has **no project, or one, fixed at its first message** (the owner's row 23 keeps a chat with no project possible; that the project is fixed at the first message follows a thread's fixed home, [ADR 0076](../../architecture/09-architecture-decisions.md) decision 6, and is the design's rule, not a separate answer).

| Surface | What |
|---|---|
| the run that creates the thread | `forwardedProps["vymalo.project"]`: a project id. Read on every run: a member that is not a string of that form is a 400 `bad_request`. Applied only when the run **creates** the thread |
| a run on a thread that has a project | naming the **same** project is accepted (a redelivery); naming **another** is 409 `project_fixed`; naming none is accepted |
| the project is not the caller's to use | 404, the same as for an id that never existed |
| the project is archived | 409 `project_archived`, and nothing is created |
| the thread read back | `projectId` (read only, absent for a chat with no project) |
| the chat list | filtered by `project=<id>` |

The last two are **gaps of `chat-api.yaml`** and the first is a new member of `forwardedProps`; none is added by this page (see
[ADR 0093](../../architecture/09-architecture-decisions.md), the API epic's process).
