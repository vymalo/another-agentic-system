# The orchestrator's configuration file: sharing

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `sharing`

A thread can be shared by a revocable link ([ADR 0040](../../architecture/09-architecture-decisions.md)). The section is the
deployment's **cap** on what any thread may be shared as; **absent, nothing is shared** (`mode: disabled`), so a file with no
`sharing` behaves as before. What is served is the narrower of a thread's own visibility and the cap, read when a link is opened:
lowering the cap narrows every link at once with no data change, and raising it again brings them back. The file is read once at
startup, so a change of the cap is a restart, which also ends every open stream. **Roll the build out everywhere before raising
`mode` above `disabled`:** an older build cannot read a log that holds a `thread_shared` event (migration `0015`).

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `sharing.mode` | `disabled` \| `internal` \| `public`, `disabled`. `internal`: signed-in people who have the link; `public`: anybody who has it, signed in or not | — | now (S-B2, ADR 0040) |
| `sharing.secret` | **secret**, ≥ 32 bytes, **never the same as `threadTools.secret`**; required unless `mode` is `disabled`. A link is `base64url(nonce ‖ HMAC-SHA256(secret, "share/v1" ‖ thread_id ‖ nonce)[0..16])`: a copy of the database alone cannot make one, and the owner can always copy their link again (the server recomputes it from the thread's row under the current secret). Losing it ends every link until the owners copy them again | — | now |
| `sharing.previousSecret` | **secret**, ≥ 32 bytes, not the current one, not `threadTools`'s; needs `secret`. For verifying only (a rotation): links made under either still open, and a re-copied link carries the new MAC. Drop it after the owners have had time to copy, or accept that every link made under the old secret then 404s (the nonce is intact; the owner's next copy works) | — | now |
| `sharing.public.stepIo` | boolean, `false`; a public reader sees steps' labels and states, not their input, output and detail. **Only with `mode: public`** (a key that does nothing is an error) | — | now |
| `sharing.public.files` | boolean, `false`; a public reader cannot open the thread's files. Only with `mode: public` | — | now |
| `sharing.rateLimit.perLinkPerSecond` | 1 to 1000, `10`; requests a second to one link's public routes. Only with `mode: public` | — | now |
| `sharing.rateLimit.totalPerSecond` | 1 to 10000, `100`; requests a second to all links together. An answer of 404 costs this bucket five tokens instead of one, so guessing tokens is throttled | — | now |
| `sharing.rateLimit.streamsPerLink` | 1 to 100, `5`; open public streams of one link | — | now |
| `sharing.rateLimit.streamsTotal` | 1 to 1000, `50`; open public streams in all | — | now |

The limits are per process and the numbers are the ADR's starting points, *unverified* under load. **`mode: public` has the
limiter always** (the keys above only tune it): the public routes are mounted behind it in every composition this binary makes, and
a composition of `orch-api` that builds none (`ApiConfig::public_limits: None`) serves the public routes as the one 404 and is
refused by `ApiConfig::check` when the cap is `public` (the binary maps that to exit 78): the order the owner asked for, the limit
before `public`, is enforced by the code. `sharing.secret` is one of the **fourteen** secrets of the contract (with
`sharing.previousSecret`). `server.publicUrl` is the address a link is shown under (`<publicUrl>/s/<token>`); without it a link is
the path `/s/<token>`. The cap is **not** in [`GET /api/config`](every-key-continued-3.md#get-apiconfig) (its body is `{ui, search}`): the web learns it per
person from `GET /api/me` (`sharing`, the cap when the person's roles hold `thread.share`, else `disabled`).

### `retention`

A thread with no active job (not `queued`, `working` or `verifying`, and no running ask) whose **last event** is older than the
retention is erased by a sweep, through the same path as the person's own delete ([ADR 0043](../../architecture/09-architecture-decisions.md)):
the log, the files, the search index and the notifications go, its edits and child sessions with it, and a fork is kept. Pinning,
archiving and reordering are not events, so they never keep a thread alive. A thread that works is never erased; it is looked at
again at the next pass. The section is optional and **an absent section changes nothing about a file that was valid** beyond the
default below: 90 days are kept. The file is read once at startup, so a change is a restart.

The other keys are the classes of [ADR 0094](../../architecture/09-architecture-decisions.md), one key each. The owner decided on
2026-11-24 that every class has an open-source default of 90 days. An age is a whole number of days from 1 to 36500. The word
`forever` keeps a class for ever, and nothing else does. `0`, a negative number, a decimal, a quoted number and any other word are
refused at startup (exit 78), naming the key and quoting nothing. A deployment that sets nothing loses its finished inbox rows after 90
days, where today they are kept for ever.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.threads.days` | 1 to 36500, `90`. Days a thread is kept after its last event. A sweep runs once at start and then every `retention.sweepIntervalSecs`, in every process that runs workers (`all` and `worker`), reads 100 threads at a time oldest first and logs one line with the count when it erased any (no person, no thread). Several replicas may run it | — | now |
| `retention.inboxDays` | 1 to 36500 or `forever`, `90`. Days a finished inbox row (`applied`, `expired`, `dead`) is kept after it last changed, and the watches of a thread with no live job that has been idle as long. A row that is `pending`, `parked` or `inflight` is never removed. **Below 7 days it is refused (exit 78) when `webhook-github` or `webhook-generic` is mounted**, and the error names the senders: a shorter age would let a late redelivery look new. `forever` always starts | — | now (ADR 0094, R1 to R3) |
| `retention.sweepIntervalSecs` | 1 to 86400, `600`. Seconds the thread sweep, the inbox sweep, the local journal sweep, the file age sweep and the orphan sweep rest between two passes. A pass removes at most 500 rows at a time, oldest first. It runs in every process that runs workers (`all` and `worker`); replicas skip the rows another one holds | — | now (R2) |
| `retention.agentJournalDays` | 1 to 36500 or `forever`, `90`. Days a finished run of the local agents is kept after it last changed, with its journal, for each kind of local agent. A run that is still open is never removed. Only a build with `agent-local` has local agents; the sweep runs in `all` and `worker`, and the store takes at most 500 runs at a time. Replicas skip the rows another one holds | — | now (R4) |
| `retention.filesDays` | 1 to 36500 or `forever`, `90`. Days after the last activity of a thread before its files go. The age counts from the thread, never from the upload, so a conversation that is still used keeps its files. The thread and its log stay, and the log still names each file. A file the sweep removed is answered with `410` and `code: file_erased` by the route that reads it (see below). The sweep runs in `all` and `worker` when an artifact store is configured, reads 100 threads at a time oldest first, and logs one line with two counts when it erased any (no person, no thread, no file). A removal that fails is a warning and is tried again by the next pass | — | now (R5) |
| `retention.orphanFilesDays` | 7 to 36500 or `forever`, `90`. Days an object that no artifact names is kept. Below 7 the file is refused, because a presigned upload URL can live seven days. The age is the store's own time of the object: the last time it was written, uploaded or copied. An object younger than the age is never touched. An object counts as named when an `artifact` event or a message part of its thread's log carries its hash; the log decides, never the store. The objects of a thread that does not exist go, and those of a thread with a running job stay. The sweep runs in `all` and `worker` when an artifact store is configured, lists 500 objects at a time, and logs one line with one count when it removed any (no person, no thread, no file). A store that cannot list, or a failure, is a warning, and the next pass tries again | — | now (R6) |
| `retention.files` | `orchestrator` or `bucket`, `orchestrator`. Who removes the files of idle threads. `bucket` leaves it to the lifecycle rule of the bucket: no age sweep runs and `filesDays` is not used. It needs `artifacts.store: s3`, else the file is refused (exit 78). A process that runs workers reads the lifecycle configuration at start and **refuses to start** when it finds no enabled rule (exit 78) or when the bucket fails while it reads the rule (exit 69, so a restart may succeed); what the rule says is never checked. The credentials need `s3:GetLifecycleConfiguration`. The orphan sweep still runs | — | now (R7) |

The inbox sweep cuts at now less the age and removes only finished rows last changed before the cut. A redelivery whose row is still
there is a duplicate; one whose row has gone is a new message. That is why the age has a floor. The built-in floor is 7 days for both
senders. It is a deliberately safe bound. The redelivery window of GitHub is not verified yet, and the one of a CI system is its own.
A sweep logs one line with two counts when it removed anything, and no row, key or person.

The file age sweep marks the files of a thread as erased before it removes them. The mark lives in a table of its own, because the log
is never rewritten. A file the store no longer holds, in a thread with the mark, gets `410` and `code: file_erased`. The legacy route
and the three file procedures (`readArtifact`, `readSharedArtifact` and `readPublicSharedArtifact`) say it. A file that
never was is still `404`. A procedure's client sees a not-found error whose message starts with `file_erased:`, because CrateStack has
no status for a gone resource. A thread that is used again keeps new files, and loses them again after the age. If a removal fails, the
mark stays and the next pass removes the files. The files of a child session go with its parent thread.

### `usage`

The usage ledger of the people ([ADR 0065](../../architecture/09-architecture-decisions.md)) keeps **counts** per person, task and UTC
month, and `GET /api/me/usage` puts a price on a month **when it is read**, with the table below: changing a price re-prices every
month, and the answer names the table that priced it (`prices`, `sha256:` and 16 hex digits of the parsed table, the same whatever
the order of the entries or how a price was written). The section is optional and **an absent section changes nothing about a file
that was valid**: 24 months are kept and nothing is priced. The file is read once at startup, so a change is a restart.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `usage.retentionMonths` | 1 to 1200, `24`. How many UTC calendar months are kept; **the current month is one of them** (24 keeps this month and the 23 before it). A sweep removes older months, 1000 tasks at a time, every hour, in every process that runs workers (`all` and `worker`). The real number is the owner's and the law's (M5) | — | now (ADR 0065, PR 2) |
| `usage.prices.currency` | exactly three upper-case ASCII letters (the shape of an ISO 4217 code; whether it names a currency is not checked); required with `usage.prices`. One currency for the deployment | — | now |
| `usage.prices.models[]` | at most 256 entries: `provider` (optional, 1 to 128 bytes), `model` (1 to 128 bytes) and three **decimal strings**, all required: `input` (per million input tokens that were not read from a cache; **tokens written to a cache are input tokens and are priced here**), `cachedInput` (per million input tokens read from a cache; a model with no discount says its `input` again) and `output` (per million output tokens; **reasoning tokens are output tokens**, priced here). A usage line matches the entry with the **same provider** (an absent `provider` matches a line that reports none, and only those) **and the same model, exactly**: no case folding, no prefix. Two entries for one provider and model are refused, naming the first | — | now |
| `usage.prices.sandbox.cpuCoreHour`, `.gibHour` | **decimal strings**, both required in the block: the price of one CPU core for one hour and of one GiB of memory for one hour, applied to what the pod *requested* for the time the commands took. Absent block: sandbox lines are **unpriced** | — | now |

**A price is a decimal string**: digits, then optionally a point and one to six more digits, at most `1000000` (1 000 000 currency
units per million tokens or per hour); no sign, exponent, space, separator or leading `+`. It is read exactly into millionths of the
currency unit with no floating point anywhere, so a price written as a YAML **number** (`input: 0.40`) is refused as a type error
("expected string"), because a float cannot hold `0.1`; quote it. More than six decimals is refused, not rounded. `"0"` is a price (a
model that costs nothing says so); a model or a sandbox with **no** entry is *unpriced*, which is not the same, and the answer says it
(`"price": null`, `"complete": false`).

The refusals name the key path (`usage.prices.models[1].cachedInput`) and say what a price looks like; none quotes the value. How a
line is priced (one division per line, rounded half up, and what makes a line unpriced) is in
[`chat.cstack`](../../../orchestrator/schema/chat.cstack) `GET /api/me/usage` and ADR 0065.

