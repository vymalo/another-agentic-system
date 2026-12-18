# A2A extension: thread tools (v1): The message, part 10

Part 10 of [A2A extension: thread tools (v1): The message](the-message.md).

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

Next: [part 11](the-message-11.md).
