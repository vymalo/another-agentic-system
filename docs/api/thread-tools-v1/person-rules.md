# Thread tools: rules of the `person` member

Part of [the `person` member](person-member.md).

- **The whole thread, not the job.** The person's messages of every job: a repository named in job 1 must not be stranded by a job-2 answer. A message sent while the agent works (`steer`, `interrupt`) counts.
- **Origins.** `agui` (the chat) and `mcp` (a program holding the person's token) are both a person's: the token, not the hand, makes a message the person's, the rule the addressed agent already lives under. A webhook writes no `user_message`. An origin added later that is not a person's is left out by `Origin::is_person`.
- **Forks.** A fork's log begins with a copy of its parent's events up to the cut ([ADR 0029](../../architecture/09-architecture-decisions.md)), so the copied `user_message`s count.
- **Only on an ask.** Never on the addressed agent's message (the core refuses a `main` grant that carries it, `ToolsGrant::is_consistent`), never for the verifier, never without a token. `said` may be empty.
- **Known gap.** A person's form answers (`ui_action`) are not carried: the orchestrator cannot tell a typed field from a chosen option. The person can write the name in a message. A cut entry carries no mark, so a name split at byte 4096 is a shorter, different name the asked agent refuses. Both fail closed: fewer repositories count, never more.
- **Cost.** The dispatcher reads the log forward in pages for each ask (`App::person_said`), keeping at most 64 KiB. An unreadable log leaves the row to be claimed again.

More: [the adam-rs side](person-adam.md).
