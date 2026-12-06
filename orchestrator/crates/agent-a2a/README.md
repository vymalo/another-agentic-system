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

## Features and environment

No Cargo features. The crate reads no environment variables; bearer tokens
arrive in the endpoint's `AgentTransport::A2a { card_url, bearer }` (the binary
resolves `tokenEnv` from `AGENTS_FILE`); the adapter serves that transport only.
An `AgentTransport::Local` endpoint (an agent hosted in-process) is answered with
`AgentError::Unsupported` by every operation, never dereferenced as a card URL.

## Data parts and file ids (ADR 0128)

A `SendRequest` with `data` or `files` is answered `Unsupported` before the card is read, a steer included: nothing is sent. A
later change maps them, only to a card that lists the type and the file extension.

## See also

[`orch-ports`](../ports/README.md),
[`orch-a2a-mapping`](../a2a-mapping/README.md),
[`orch-testsupport`](../testsupport/README.md),
[`orch-e2e`](../e2e/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

**Schedules.** `A2aAgentClient` implements `AgentClient::schedule_call` and `scheduled_firings` (`schedules/v1`). The first sends a message that activates the extension, only when the card read for that call lists it. The second runs a bounded `ListTasks` for the contexts `schedule/<id>@<due>`. An endpoint on the compact wire gets `NotOffered`.
