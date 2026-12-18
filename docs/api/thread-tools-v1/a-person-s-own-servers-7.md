# A2A extension: thread tools (v1): A person's own servers, part 7

Part 7 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

- **Re-checked at each call:** that the server is still attached to the thread, that its owner still owns it, and that the
  feature is still on. A server detached or deleted after the agent listed its tools is not on the endpoint any more
  (`-32602`, no step, no lease). The relay has the owner's identity from the thread and not their roles, so it cannot see a
  revoked `tools.user.add`; **the application does**: the next message, steer, stop & send, UI action or fork of an owner who no
  longer holds the permission takes their own servers off the thread **in the same commit**, before the message (a
  `tools_detached` event), so the job reads a set without them and this check then refuses the call. A job that is already
  running keeps its servers until it ends, and a job the system starts (a CI report, the verifier, a timer) uses the set the
  person's last message left. `userToolServers.enabled: false` stops every call at once.

Next: [part 8](a-person-s-own-servers-8.md).
