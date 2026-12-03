# A2A extension: thread tools (v1): The message

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## The message

Only when **all three** hold: the card lists the extension (read for this very message, exact URI), the request belongs
to a thread (a request to the verifier agent does not), and the orchestrator has a key and a base URL configured
(`THREAD_TOOLS_SECRET` and `THREAD_TOOLS_URL`). The message metadata then has:

```json
{"metadata": {"https://agents.vymalo.com/a2a/extensions/thread-tools/v1": {
  "url": "https://orchestrator.example/thread-tools/1b4e28ba-2fa1-11d2-883f-0016d3cca427/mcp",
  "token": "<the JWT of the next section>",
  "expiresAt": "2026-10-01T14:00:00Z"
}}}
```

`url` is `THREAD_TOOLS_URL` plus `/thread-tools/<threadId>/mcp`. `expiresAt` is the token's `exp` as RFC 3339. The URI
is also added to the `A2A-Extensions` header and to `message.extensions`. **Every message gets its own token**, a
follow-up included; an agent keeps using the newest one it was given, and a task that outlives its token is why the
lifetime is long (below). When servers are attached to the thread the metadata also has [`attached`](#the-attached-member),
and an asked agent's message also has [`person`](#the-person-member), what the person said in the thread (*2026-10-17*).

The orchestrator never writes the token to the event log, to the outbox payload or to any log or trace field. What
travels inside the orchestrator is a non-secret grant (the thread, the job, the agent, the caller and the depth) on the
send request; only the A2A adapter mints the token, at the moment it sends, and the types that hold it print
`[redacted]`. The agent must treat it as a secret: not in the model's context, not in its own logs.

*Built and tested (2026-10-01):* a message to a card without the exact URI (another version, a trailing slash, another
scheme or case), from an adapter with no keys, or for a request with no grant (the verifier's) is exactly the message it
was before the extension existed; the card is read for every message, so an agent that drops the extension gets nothing
from the next one; each message has a token of its own (`jti` is its message id). The token is searched for in
everything the system keeps or says: the adapter's tests capture every log line of a send at the most verbose level and
find neither the token, nor a segment of it, nor the key; the end-to-end test reads the event log, the thread, its
export, every AG-UI frame of the runs and, on Postgres, **every row of every table of the schema**, and finds none; a
test that makes the adapter log the metadata fails.

**An ask is never sent without the grant** (*2026-10-17*,
[ADR 0026](../../architecture/09-architecture-decisions.md)).
The rule above has one exception: a message whose grant names an asked agent (`caller = ask:<n>`), to a card that lists the
extension, is sent with the grant or not at all. When no token can be minted (a mint error, which is a bug; or a worker replica
started from a configuration that omits `threadTools` while the control plane still serves the endpoint: the configuration is
both-or-neither for every role and `ask_agent` exists only on that endpoint, so a deployment with no issuer anywhere has no
asks to send) the adapter sends nothing and answers `NotSent`; the ask fails at once, with `ask_finished.error` "the ask was not sent: no
thread-tools token could be minted (no issuer is configured)" (or the mint error in the parentheses), no task starts and the
job goes on. The reason is that the asked agent reads `caller` from the token to know that an agent asked it (adam-coder
asks nobody for consent in such a run): without the token it would take the ask for a person's. The addressed agent's message
is still sent without the grant in that case, and a card without the URI still gets the plain message, ask or not.

### The `attached` member

*Built 2026-10-02 (slice 8, first half).* When MCP servers are attached to the thread
([ADR 0024](../../architecture/09-architecture-decisions.md)), the metadata above also has `attached`:

```json
{"https://agents.vymalo.com/a2a/extensions/thread-tools/v1": {
  "url": "https://orchestrator.example/thread-tools/1b4e28ba-2fa1-11d2-883f-0016d3cca427/mcp",
  "token": "<the JWT>",
  "expiresAt": "2026-10-02T14:00:00Z",
  "attached": [
    {"server": "websearch", "name": "Web search", "description": "Search the web."}
  ]
}}
```

| Member | Meaning |
|---|---|
| `server` | The server's id, as the deployment lists it: `^[a-z0-9][a-z0-9-]{0,30}$`. It is the prefix of the server's tools on the endpoint (`websearch__search`). |
| `name` | The display name, 1 to 80 characters. |
| `description` | Optional, at most 500 characters. |

- It is a **hint for the model's instructions** ("a web search is attached"), **not the list of tools**: `tools/list` is the
  truth, computed for each request, so a server attached after the message was sent is listed from the next request on and
  one detached is gone.
- It is the servers attached to the thread **at the moment of the send** that the thread's agent may use (a server whose
  `agents` list leaves the agent out is never attached to its threads, and is left out here too), at most 16, in the order
  of their ids, and **omitted when there are none**. A thread with servers attached and an agent whose card lacks the
  extension gets nothing, and the screen says so before the person sends (ADR 0024).
- It carries **never a URL, a header or a credential**: the agent reaches a server only through the endpoint.
- An asked agent ([`ask_agent`](ask-agent.md#ask_agent)) gets `attached` for the servers allowed for **it**.

*Built and tested (2026-10-02):* the dispatcher reads the thread's set when it **sends** (a retry sends what is attached
at the retry, and a server attached or detached between two messages is told or dropped by the next one), keeps those
the deployment lists for the thread's agent (a server it no longer lists is not told) and puts them in the grant; the A2A
adapter writes `attached` only into a message that carries the grant, so a card without the extension, an adapter without
keys and a request without a grant (the verifier's) get exactly the message they got before. The thread's agent in the
orchestrator's end-to-end tests is one whose card lists the extension (told) and one whose card does not (not told, the
message untouched). *(When this paragraph was written the relay was not built, so the endpoint listed `get_ui_catalog` and `turn_output` whatever was
attached. The relay is built, 2026-10-02: see below.)*

### The `person` member

*Built 2026-10-17* ([ADR 0026](../../architecture/09-architecture-decisions.md),
the owner's decision with adam-rs ADR 0036, the bullet "Decided, a follow-up" under its "Amended 2026-10-17 (an asked agent)":
*verified 2026-10-17*, adam-rs `main` at `a3c3f01`). The message of an **asked** agent
([`ask_agent`](ask-agent.md#ask_agent), `caller = ask:<n>`) also says what the person said in the thread:

```json
{"https://agents.vymalo.com/a2a/extensions/thread-tools/v1": {
  "url": "https://orchestrator.example/thread-tools/1b4e28ba-2fa1-11d2-883f-0016d3cca427/mcp",
  "token": "<the JWT>",
  "expiresAt": "2026-10-17T14:00:00Z",
  "person": {"said": ["Set up acme/widgets for me, branch main", "yes, go ahead"], "omitted": 3}
}}
```

| Member | Meaning |
|---|---|
| `said` | The `text` of every `user_message` of the thread that is a person's, **oldest first, as written**: no fork preamble, no rewriting. Whitespace-only texts are skipped. Credential-shaped text is redacted as a step's text is (`redact_text`, [ADR 0030](../../architecture/09-architecture-decisions.md)): a pasted token never travels to an asked agent, a repository name or URL survives. Each entry is then cut to its first 4096 bytes (`MAX_PERSON_SAID_ENTRY_BYTES`, the same number as a fork's history entry), on a character boundary. |
| `omitted` | How many of the **oldest** texts were left out whole so that the entries together stay within 64 KiB (`MAX_PERSON_SAID_BYTES`). Present only when above 0. |

- **Why.** An asked agent sees only the asking model's words. adam-coder decides which repositories it may touch without
  consent from the repositories the person named in their own words; in a run another agent started, the only words it had
  were a model's, so a prompt-injected chat model could name any repository. The owner decided (2026-10-17) that in such a run
  only the repositories the person named count, and that **the orchestrator** passes the material, as a structured field it
  writes itself, never a model.
- **Words, not a list of repositories.** The rule of what names a repository (hosts, the default host, a bare name, a URL, a
  `git@` form) is the agent's (`bin/adam-coder/src/tools/named.rs` of adam-rs, *verified 2026-10-17* at `a3c3f01`); this
  orchestrator is protocol-agnostic and
  knows nothing of repositories (invariants 1 and 7). The field carries what the person wrote, and the asked agent applies its
  own rule to it.
- **The whole thread, not the job.** The person's messages of every job, oldest first: adam-coder's own rule counts a
  repository named in the first task as one the person named, and a job-only field would strand one the person named in an
  earlier job (person: "set up acme/widgets" → the agent asks a question → the person answers in a new job → that job's ask
  would carry only the answer). A message sent while the agent works (`delivery: steer` or `interrupt`) is the person's and
  counts.
- **Which origins.** `Origin` has two values and both are a person's: `agui` (the chat) and `mcp` (a program holding the
  person's token). An `mcp` message is written by a program holding the person's token, often a model-driven client (Claude
  Code, opencode): it is the **token, not the hand, that makes a message the person's**, and that is the rule the addressed
  agent already lives under (adam-coder counts a repository named to it over MCP as the person's), so the same rule holds
  here. A webhook writes no `user_message` (it writes a `ci_result`), so nothing is left out today; an origin added later
  that is not a person's is left out by `Origin::is_person` in the core, which the match forces a decision on.
- **Forks.** A fork's log begins with a copy of its parent's events up to the cut
  ([ADR 0029](../../architecture/09-architecture-decisions.md); *verified 2026-10-17*: the Postgres store copies
  `… FROM events WHERE thread_id = $2 AND seq <= $3`, every kind, and the memory store filters `seq <= cut`), so the copied
  `user_message`s count on their own, and the agent of a fork is told what the person said in the parent too.
- **Only on an ask.** Never on the addressed agent's message (it has the messages themselves; the core refuses to mint a
  `main` grant that carries it, `ToolsGrant::is_consistent`), never for the verifier (no grant), never without a token (it rides
  under the URI, so a card without the extension gets nothing, as before). `said` may be empty (a thread whose person
  messages are all blank).
- **Known gap.** A person's **form answers** (`ui_action`: typed fields and notes) are not carried: without the form the
  orchestrator cannot tell a typed field from a chosen option. The person can write the name in a message. The effect is
  fail-closed: fewer repositories count, never more. A cut entry carries no mark either, so a repository name split at byte
  4096 is a shorter, different name; the asked agent's rule then refuses it, and the effect stays fail-closed (never a
  repository the person did not name).
- **Cost.** The dispatcher reads the thread's log forward in pages for every ask it sends (`App::person_said`; no store reads
  by kind, and a new trait method would break every store), keeping at most 64 KiB while it pages. A log that cannot be read
  leaves the row to be claimed again, as a catalog that cannot be read does.
- **The adam-rs side** (the coder reading `person` in a run another agent started, and applying `named.rs` to it) landed as
  adam-rs [#116](https://github.com/vymalo/another-adam-rs/pull/116) (`ddef35e`, merged 2026-10-17 23:52 UTC; in the pin since
  2026-10-18, [ADR 0014](../../architecture/09-architecture-decisions.md)'s note of that day; *verified 2026-10-18* at
  `ddef35e`: `crates/adam-a2a-runtime/src/person.rs`, `bin/adam-coder/src/agent.rs` `carried_sayings`, adam-rs ADR 0036's *Built
  2026-10-17* bullet). `vymalo_inbound` reads the member into the context key `vymalo.person` of every message that carries the
  grant, `null` when it is missing or malformed (an entry over 16 KiB, over 128 KiB together or more than 4096 entries counts as
  malformed: fail closed, an earlier message's words go), and the key is not a protected one on purpose (a protected value is capped
  at 1 KiB). In such a run the coder hears **only** those words, from the newest message that carries the key, never the ask's text
  or the asking model's answers to `ask_user`; without the member nothing is named and `request_repository` refuses. A child run does
  not inherit the key (only the protected keys pass to a child), so a child of an asked run names nothing. This section is the
  orchestrator's side.

*Tested (2026-10-17):* the bounds in the core (order, blank texts, the cut on a character boundary, the oldest dropped whole and
counted, `Debug` without the text, a `main` grant that carries it inconsistent); the dispatcher sends the person's three
messages of a two-job thread, the steered one among them, and nothing of the agent's, and a delegation carries none; the adapter
writes the member only on an ask, `omitted` only above 0, nothing to a card without the extension, and no log line of a send
holds the words; end to end, through the real adapter, on both stores (`orchestrator/crates/e2e/tests/ask_agent.rs`).
