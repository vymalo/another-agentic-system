# A2A extension: thread tools (v1): The message, part 14

Part 14 of [A2A extension: thread tools (v1): The message](the-message.md).

- **Known gap.** A person's **form answers** (`ui_action`: typed fields and notes) are not carried: without the form the
  orchestrator cannot tell a typed field from a chosen option. The person can write the name in a message. The effect is
  fail-closed: fewer repositories count, never more. A cut entry carries no mark either, so a repository name split at byte
  4096 is a shorter, different name; the asked agent's rule then refuses it, and the effect stays fail-closed (never a
  repository the person did not name).
- **Cost.** The dispatcher reads the thread's log forward in pages for every ask it sends (`App::person_said`; no store reads
  by kind, and a new trait method would break every store), keeping at most 64 KiB while it pages. A log that cannot be read
  leaves the row to be claimed again, as a catalog that cannot be read does.

Next: [part 15](the-message-15.md).
