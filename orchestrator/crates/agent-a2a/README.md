# orch-agent-a2a

`AgentClient` over the A2A protocol (`a2a-client-lf`): live card and
release-channels discovery, streaming delegation, resubscribe, polling and
cancel.

## Where it sits

An **adapter** of the `AgentClient` port in [`orch-ports`](../ports/README.md).
An agent is an A2A agent-card URL and nothing else: no agent host, gateway or
host SDK is a dependency
([ADR 0007](../../../docs/architecture/09-architecture-decisions.md)).
Host conveniences are an optional extension, read live from the card, never
cached and failing closed
([ADR 0008](../../../docs/architecture/09-architecture-decisions.md)).
The release-channels extension itself is specified in the
`vymalo/another-agentic-platform` repository
(`docs/extensions/release-channels-v1.md` there).
Only the binary ([`orchestrator`](../../bin/orchestrator/README.md)) depends on it.
The pure mapping from A2A values to envelopes and idempotency keys lives in
[`orch-a2a-mapping`](../a2a-mapping/README.md); this crate is the client around it
(HTTP, streaming, resubscribe, errors, release channels, the thread-tools grant). It depends on
[`orch-thread-token`](../thread-token/README.md) to mint the token; nothing else of the orchestrator's surfaces.

The person's signed prompt (`prompt-statement/v1`): the live card must list the URI and the message must carry a `SignedPrompt`. Then the client writes `{user, binding}` into the message's metadata and activates the URI. It sends both members or no entry: a prompt with no binding is not sent. On `wire: a2a` the client signs nothing and needs no configuration. `tests/prompt_signature.rs` holds it.

## The compact signed wire (`wire: compact`, ADR 0126)

An endpoint is on one of two wires (`AgentTransport::A2a { wire }`). `wire: a2a` is everything above: standard A2A with an optional bearer, for an agent that is not ours.

`wire: compact` is the default and is for our own agents. `CompactTransport` (`src/compact.rs`) is an `a2a_client::Transport` over the generated client of adam-rs's `a2a.cstack`. Each A2A method is the procedure of the same name, on `POST <agent>/rpc/procedure.<name>`. The orchestrator's own leaf signs the call (`A2aConfig::signing`, see [`orch-leaf`](../leaf/README.md)). The stream mapper, the extensions and the error classes are the ones the standard wire uses.

Every input carries `caller` (`sub`, `device` and `kind` of the edge's stamp), `thread` and `iat` (now). The person's signed prompt is the `envelope` (`user` and `binding`, byte for byte), so the `prompt-statement/v1` metadata is not written. The extensions a call activates are the input's `extensions`. No bearer is sent.

The call comes from `SendRequest::person` and `TaskHandle::person` (`PersonStamp`). A call with no person, or with no leaf, is `AgentError::NotSent` and nothing reaches the agent. The agent card is still read with a plain `GET`. `tests/compact_wire.rs` runs a test agent that checks the signature with `adam_cose_stream` under the leaf's key and reads the stamp.

## Timeouts

`A2aConfig::default()`: the card read 5 s, the connection 10 s, a quiet response 90 s, and `call_timeout` 75 s. `call_timeout` bounds the opening of a message stream and every unary call. It covers a send to a sleeping cloud agent (ADR 0132). The platform holds the request for up to its 60 s wake. The agent then has 15 s for its first answer.

## Features and environment

No Cargo features. The crate reads no environment variables; bearer tokens
arrive in the endpoint's `AgentTransport::A2a { card_url, bearer }` (the binary
resolves `tokenEnv` from `AGENTS_FILE`); the adapter serves that transport only.
An `AgentTransport::Local` endpoint (an agent hosted in-process) is answered with
`AgentError::Unsupported` by every operation, never dereferenced as a card URL.

## Data parts and file ids (ADR 0128)

A message carries the `data` parts and the `files` of a `SendRequest`, and so does a steer. A file goes as one data part of
`application/vnd.vymalo.file-ref+json`, `{fileId, mediaType, size, filename?}`: the id, never a link, never bytes. The order is
the text, the files, then the data. The adapter reads no file.

The live card decides, for every message (ADR 0008). Each part's type must be in `defaultInputModes` (the type, `type/*` or
`*/*`), and a file needs the card to list `file-refs/v1` too. Else the adapter refuses the whole message with `AgentError::Unsupported`
(class `unsupported`) and sends nothing. It refuses a message that is not text the same way. The rules are the same on
the compact wire: the parts ride in the input's `message.parts`, which `a2a.cstack` carries as A2A JSON.
The check is `orch_ports::parts_refusal`, shared with the embedded engine's client and with the application's intake of a message to a running job. `FILE_REF_MEDIA_TYPE` names the type. Logs carry counts only. The contract is `docs/api/file-refs-v1.md`.

One part needs no input mode: the answer to a question set (`application/vnd.vymalo.questions-answer+json`). A card that lists
`questions/v1` takes it, as `docs/api/questions-v1/2-answers-and-helpers.md` says. A card that does not list the extension is refused it.

Tests: `tests/parts.rs`, against the in-process fake agent (`FakeAgentOptions::input_modes` sets the card's input modes).
`tests/compact_wire.rs` sends the answer to a question set on the compact wire.

## See also

[`orch-ports`](../ports/README.md),
[`orch-a2a-mapping`](../a2a-mapping/README.md),
[`orch-testsupport`](../testsupport/README.md),
[`orch-e2e`](../e2e/README.md).

## Questions

The client activates `questions/v1` on a send and a resubscribe when the card read for that call lists it, and not
otherwise. An agent that does not list it pauses with words.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

**Schedules.** `A2aAgentClient` implements `AgentClient::schedule_call` and `scheduled_firings` (`schedules/v1`). The first sends a message that activates the extension, only when the card read for that call lists it. The second runs a bounded `ListTasks` for the contexts `schedule/<id>@<due>`. An endpoint on the compact wire gets `NotOffered`. Draft: `pause` and `resume` go only to a card whose `schedules/v1` entry has `params.pause == true` (`pause_from_card`, also read into `AgentCardInfo::schedules_pause`); any other card gets `PauseNotOffered` and nothing is sent.

## `identity/v1` (ADR 0064, slice 2)

The adapter signs an assertion for each message of the person's thread when three things hold. The live card lists the exact URI with well-formed params. `A2aConfig.identity` holds an `IdentityIssuer`. The request carries an `IdentityGrant`. The adapter activates the URI and writes `{assertion, expiresAt}` under it in the metadata. A card that lists it badly, or lists it with an unknown claim, is treated as not listing it. With `required: true` a message that cannot carry the assertion is `AgentError::NotSent`; without it the message goes plain and a warning is logged. Only `wire: a2a` is touched. `tests/identity.rs` runs it against the fake agent.
