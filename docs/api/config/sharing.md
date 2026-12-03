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
the path `/s/<token>`. The cap is **not** in [`GET /api/config`](every-key-continued-2.md#get-apiconfig) (its body is `{ui, search}`): the web learns it per
person from `GET /api/me` (`sharing`, the cap when the person's roles hold `thread.share`, else `disabled`).

### `retention`

A thread with no active job (not `queued`, `working` or `verifying`, and no running ask) whose **last event** is older than the
retention is erased by a sweep, through the same path as the person's own delete ([ADR 0043](../../architecture/09-architecture-decisions.md)):
the log, the files, the search index and the notifications go, its edits and child sessions with it, and a fork is kept. Pinning,
archiving and reordering are not events, so they never keep a thread alive. A thread that works is never erased; it is looked at
again at the next pass. The section is optional and **an absent section changes nothing about a file that was valid** beyond the
default below: 90 days are kept. The file is read once at startup, so a change is a restart.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.threads.days` | 1 to 36500, `90`. Days a thread is kept after its last event. A sweep runs once at start and then every hour, in every process that runs workers (`all` and `worker`), reads 100 threads at a time oldest first and logs one line with the count when it erased any (no person, no thread). Several replicas may run it | — | now |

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
[`chat-api.yaml`](../chat-api.yaml) `GET /api/me/usage` and ADR 0065.

### `promptStatement`

*Built 2026-11-28 (ANR-1430; [ADR 0087](../../architecture/09-architecture-decisions.md),
the note of 2026-11-25).* On the cloud path the orchestrator signs a **prompt statement** of its own beside the person's
envelope, and the verifier behind the model gateway's authorizer checks it. This section is the statement's `aud` and the
key it signs with. **Absent: signing is off.** The process starts, and **no statement metadata goes with an agent's
messages**, even to an agent whose card lists the `prompt-statement/v1` extension; a verifier must then refuse those
calls. The file is read once at startup, so a change is a restart. The section has no variable.

**The statement goes on the messages (ANR-1425, 2026-11-28):** with the section, the A2A client builds one at send time
from the parts it sends (`content_sha256`, the A2A ids, `aud`, `agent`, and the `sub`, `azp`, `thread` and `src` the
dispatcher knows) and signs it with the configured key, **only** when the live card lists the exact URI (ADR 0008, fail
closed); it puts `{statement, user}` in the message's metadata with the URI activated. A message from a client the token
names (`azp`) gets one; a message with no client (the proxy header, an MCP static token, a schedule) and every message
of the orchestrator's own (a rework, an ask, the verifier) gets none. Nothing of the statement or the envelope is
written to the log. The statement's `user` member is **`null`** today: the person's claims are computed at intake, where
the integrity rule runs (ANR-903), but they are not carried to the send path, so the envelope rides beside the statement
for the verifier to check on its own.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `promptStatement.aud` | an origin in its normal form, like `https://gateway.example.com`: `http` or `https`, a lower-case host (an international name as punycode), a port only when it is not the scheme's default, and nothing after it, not even a slash; required with the section. The model gateway's origin: the `aud` of every statement, taken from here and never from a request. A deployment's value, not a constant | — | now |
| `promptStatement.signer` | `static`, required with the section. The only signer built: an Ed25519 key and a certificate chain read from files, **never renewed or revoked**, which is why it is for tests and a `production` process refuses it. It needs the binary's off-by-default Cargo feature `prompt-signer-static`; a build without it refuses the file (exit 78) rather than signing nothing. The PKI signer is its own change | — | now |
| `promptStatement.static.key` | **secret**, required with `signer: static`. The Ed25519 private key, a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`), by reference. A value that is not one stops the process at startup (exit 78), naming this key and never its text | — | now |
| `promptStatement.static.chain` | a file of PEM certificates, 1 to 1024 characters, required with `signer: static`: the leaf first, the root left out. Relative to the configuration file's directory, read at startup, and the file must hold a `CERTIFICATE` block | — | now |

A `production` process refuses `promptStatement.signer: static` (exit 78, naming the key): a deployment's signer is
certified by a PKI and renews itself, and this one is a test signer. The same file starts in `development`, where the
binary decides whether its feature is in the build. `promptStatement.aud` follows `server.publicOrigin`'s rules: an
origin in its normal form, and `production` refuses a plain `http://` one except for `localhost`, `127.0.0.1` and
`[::1]`. With no signer, nothing is signed: the section is the only way to have one, and a section without a signer is a
shape error.

```yaml [orchestrator.yaml]
promptStatement:
  aud: https://gateway.example.com
  signer: static
  static:
    key: { file: /run/secrets/orchestrator/prompt-signer.key }
    chain: /etc/orchestrator/prompt-signer-chain.pem
```
