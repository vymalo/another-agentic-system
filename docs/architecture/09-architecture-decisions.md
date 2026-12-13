---
sidebarTitle: "9 · Architecture decisions"
---

# Architecture decisions

This page lists every architecture decision record (ADR) of another-agentic-system by number and title.
The owner keeps the ADRs, with their status, reasons and amendments, in a private context repository.
When a page here cites "ADR 0034", it means the row with that number below.

| ADR | Title |
|---|---|
| 0001 | Orchestrator: a Rust state machine on Postgres |
| 0002 | Verification over consensus |
| 0003 | git is the durable artifact; workers are ephemeral |
| 0004 | Protocols as closed enums, not a dynamic adapter registry |
| 0005 | Model access through any OpenAI-compatible endpoint |
| 0006 | Chat surface: Next.js + assistant-ui with an external store |
| 0007 | Protocol-only dependencies: an agnostic orchestration layer |
| 0008 | Optional another-agentic-platform integration via an A2A extension |
| 0009 | Swappable implementations, selected at build time |
| 0011 | Chat surface: shadcn/ui on Tailwind v4, kebab-case feature layout |
| 0012 | AG-UI as the user-facing protocol |
| 0013 | A2UI for generative UI |
| 0014 | adam-coder is the default agent, over plain A2A |
| 0015 | Control plane and workers on adam-rs, with in-process agents |
| 0016 | Inbox, timers and the job ledger on the thread |
| 0017 | CI results by webhook: GitHub and a generic signed shape |
| 0018 | Configurable verification gate and a bounded rework loop |
| 0019 | MCP server over streamable HTTP: bearer first, OIDC later |
| 0020 | A thread is a conversation: a message on a finished thread starts its next job |
| 0021 | Context across A2A tasks: same context, `referenceTaskIds` |
| 0022 | The platform provisions A2A agents; the system discovers them |
| 0023 | A UI component catalog, sent at conversation start, with a refetch seam |
| 0024 | MCP tools attached per conversation, from the UI |
| 0025 | Nested steps: events carry their source path |
| 0026 | Agent mentions as structured references |
| 0027 | Live text is relayed, not stored |
| 0028 | devcontainer.json is the workspace environment contract |
| 0029 | Forking a thread copies its log |
| 0030 | A step carries its input and output, bounded and redacted |
| 0031 | Working text and the turn's answer |
| 0032 | Files from agents live in an artifact store; the log keeps references |
| 0033 | The orchestrator is an OAuth2 resource server; roles map to permissions |
| 0034 | One YAML configuration file; secrets by reference |
| 0035 | Utility model tasks: title, description and suggestions, each with its endpoint, model, prompt and language rule |
| 0036 | Sending while an agent works: steer, or stop and send |
| 0037 | The MVP is complete against its build order |
| 0038 | One agent definition, linked into each tool |
| 0039 | Nobody reads another person's thread |
| 0040 | Sharing a thread: private, internal or public, by a revocable link |
| 0041 | Deployed with Helm on Kubernetes; secrets by ExternalSecret |
| 0042 | The thread list is the owner's: pin, archive, order and nesting on the row; a fork is made by its first message |
| 0043 | Deleting a thread erases it |
| 0044 | A model's reasoning is shown beside the answer and logged once |
| 0045 | The admin dashboard is an area of the web; permissions are Keycloak roles; who may use a platform agent comes from its registry entry |
| 0046 | People add their own MCP servers from the UI; their secrets live in a credential broker, never here |
| 0047 | One UI for web, desktop and mobile; each signs in as a public OAuth client |
| 0049 | The coder is shown as Adam, an agent may have aliases, and a step may carry the OpenCode icon |
| 0050 | The chat agent has sub-agents: a researcher, a writer and a planner |
| 0053 | A thread export says which builds made it |
| 0054 | The web holds its own tokens: a public client, DPoP-bound, an offline refresh token in IndexedDB |
| 0055 | The agent assigns the A2A context: a thread's first message names none, and the binding adopts what the agent answers |
| 0056 | Token usage per model call: logged once, projected to AG-UI, drawn as a ring beside the composer |
| 0057 | A browser agent: an adam folder with obscura as its sidecar |
| 0058 | Large files go up through a presigned URL the orchestrator gives the agent |
| 0059 | A thread opens at its end: the transcript is seeded off screen and shown at the bottom; a paged history read is built only if that is not enough |
| 0060 | The client keeps a bounded copy of recent threads behind a `ChatStore` port |
| 0061 | The person picks an access tier for each message; the agent keeps to it, and nothing is passed down |
| 0062 | The person picks a network tier for each message; the agent keeps to it, and nothing is passed down |
| 0063 | An OpenAI-compatible model endpoint per thread on the orchestrator: the agent asks for its model, and no model key travels in A2A |
| 0064 | The person reaches the agent as a signed assertion, links their GitHub account, and the coder checks their access before it touches a repository |
| 0065 | A usage ledger per person: counted per task by month, written in the commit of the event, outliving the thread |
| 0066 | A fair share of the dispatcher: a claim orders the due rows by each person's load |
| 0067 | The plan to LibreChat-grade, and the client-agnostic rule |
| 0068 | A person searches their own threads: whole words by their start, the rules in the contract, a derived index in the commit of the event |
| 0070 | A person's prompt library: saved prompts with variables that are catalog questions, rendered by the server, shared by role |
| 0071 | Embeddings and vector search use pgvector, behind a port |
| 0072 | Child sessions are nested threads, followed through `child-sessions/v1` |
| 0073 | Withdrawn |
| 0074 | Agent-team: several primary agents in one chat, handing off and fanning out, with the person in the loop |
| 0075 | A2UI v1.0, a hard cutover, and `ui-catalog/v2` |
| 0076 | The orchestrator as a library in an application |
| 0077 | Push notifications for a person's runs, delivered by the deployment's own services |
| 0078 | Read aloud with the device's voice, and the keyboard help |
| 0079 | An agent's own commands, listed from its card |
| 0080 | Requests to a tool server are signed for the person: MCP `2026-07-28`, one header, the thread's owner |
| 0081 | Limits per person before a run starts: the role's allowance, checked before dispatch |
| 0082 | A stream ends after a minute and is reopened; a message keeps the id its client made |
| 0083 | Trusted components: the agent names one, the client draws it, and a secret never enters the data model |
| 0084 | The run lease: the broker binds a run and lends its model credential to the injector |
| 0085 | The interface's language travels with the message, as a hint |
| 0086 | A person picks a model or a reasoning level, for a thread or a message |
| 0087 | A signing app signs each prompt, and the orchestrator refuses an unsigned one from it |
| 0088 | A person's schedules live in the orchestrator, and each firing is a thread they can open |
| 0089 | The run identity stays the agent's task id, bound when the orchestrator first sees it |
| 0090 | Published clients of the chat API are generated from the contract and built on the reference client |
| 0091 | A person's memory is off until they turn it on, one switch per agent, and a saved note is stored at once |
| 0092 | A window is a port on the server side of a run, and the orchestrator serves its tools |
| 0093 | A project groups a workspace's repositories, instructions and defaults, and a chat starts from one |
| 0094 | Retention is one sweep per class, one key each, and a default of 90 days |
| 0095 | A mission: a goal, a limit and a plan the person approves, run as tasks on branches and accepted by a verifier that did not write them |
| 0096 | A held stream is a projection of the log, so an agent sleeping is invisible to it; the activator is what a wake costs |
| 0097 | A thread has one home region; a deployment in several regions shares no log |
| 0098 | Deleting an account erases what a person owns and keeps only counts, for a set time |
| 0099 | A terminal client and a headless server are clients of the one chat API |
| 0100 | A thread nobody reads goes cold to object storage and comes back on the next message |
| 0101 | A cloud run's model calls are signed for the run, and the injector stays only for custom cases |
| 0102 | CBOR is a second media type of the chat API's JSON bodies |
| 0103 | A person's own agent is made and kept ready before their message is accepted |
| 0104 | An inspector reads a run, and "replay from a step" is a fork of the journal into a new run |
| 0105 | Helm 4 only, and Kubernetes 1.37 as the floor |
| 0106 | A release tag publishes the images and the chart at one version |
| 0107 | The SQL adapters keep their rules in the database |
| 0108 | A run is charged to the identity provider's `sub`, and an ended run is still answered to the meter |
| 0109 | A person picks an agent's mode, for a thread or a message |
| 0110 | The orchestrator presents its workload certificate to the platform |
| 0111 | The orchestrator verifies the signed rows an agent hands it, and sends them back on a fork |
| 0112 | The database pool is set from outside, with the same names in every backend |
| 0113 | Docs for people and docs for agents live apart |
| 0114 | A search server that is not the chart's pod is attached by its URL |
| 0115 | Only `tokio::sync`: no lock, once-cell or channel of `std` anywhere |
| 0116 | The agent guide is an index and its detail lives on reference pages |
| 0117 | The orchestrator serves a public API catalogue |
| 0118 | The AG-UI routes answer a CBOR sequence beside SSE |
| 0119 | The orchestrator trusts the edge's identity stamp from the edge's peers only |
| 0120 | A prompt envelope is a `COSE_Sign1` in `Prompt-User-Signature`; the JWS form is gone (amended 2026-12-03) |
| 0121 | Request body limits line up with the edge's |
| 0122 | The agents call a listener of their own, and the edge's stamp is trusted from the network alone |
| 0123 | The orchestrator forwards the person's envelope and signs nothing |
| 0124 | An optional dac-plane provisioner for a person's own coder: a host's management client behind the provisioner port and an off-by-default Cargo feature; agents stay A2A |
| 0125 | The chat API is CrateStack schemas served on `/rpc` only, with a generated Rust SDK and web client; `/api/*`, `/agui` and the OpenAPI document are gone (proposed) |
| 0129 | An agent asks a step-by-step question set through questions/v1, and the ask tool is removed (proposed) |
| 0130 | Every endpoint takes its standard form and the compact signed wire; a first-party client never sends JSON, reads CBOR, and gets files as keys |
| 0131 | A person makes, lists, deletes and shares their own cloud agents through the orchestrator, within an optional limit that is off by default; amendment 12: a person's own agent is a registry agent whose audience is its owner |
| 0132 | A person's cloud agent always sleeps when idle, and a send waits out its wake |
| 0133 | The orchestrator serves no REST: the export, the files and the downloads are CrateStack procedures; only probes, metrics, the OAuth redirects, discovery, webhooks and MCP stay plain HTTP (amends 0125) |
| 0135 | An agent asks for a tool's approval through approvals/v1, and the person answers allow or refuse by the call's id (proposed, experimental) |
