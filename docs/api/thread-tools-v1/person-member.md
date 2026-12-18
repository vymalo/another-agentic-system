# Thread tools: the `person` member

Part of [the message](the-message.md).

The message of an asked agent ([`ask_agent`](ask-agent.md), `caller = ask:<n>`) also says what the person said in the thread ([ADR 0026](../../architecture/09-architecture-decisions.md), adam-rs ADR 0036):

```json
"person": {"said": ["Set up acme/widgets for me, branch main", "yes, go ahead"], "omitted": 3}
```

| Member | Meaning |
|---|---|
| `said` | The `text` of every person's `user_message` of the thread, oldest first, as written: no fork preamble or rewriting; whitespace-only texts skipped; credential-shaped text redacted as a step's is (`redact_text`, [ADR 0030](../../architecture/09-architecture-decisions.md)), a repository name or URL surviving; each entry cut to 4096 bytes (`MAX_PERSON_SAID_ENTRY_BYTES`) on a character boundary |
| `omitted` | How many of the oldest texts were left out whole to keep the entries within 64 KiB (`MAX_PERSON_SAID_BYTES`). Present only above 0 |

**Why.** An asked agent sees only the asking model's words. adam-coder decides which repositories it may touch without consent from those the person named in their own words, and a prompt-injected chat model could name any. In such a run only the repositories the person named count, and the orchestrator, never a model, writes the field as structure. The rule for what names a repository is the agent's (`bin/adam-coder/src/tools/named.rs`). The orchestrator is protocol-agnostic. [More rules](person-rules.md).
