# R1, continued

Part of the [roadmap](../ROADMAP.md), after [R1](r1.md).

- the orchestrator's own model calls through Agent Router with the person's credential ([sys#338](https://github.com/vymalo/another-agentic-system/issues/338) slice 4);
- a second client forks, edits and regenerates safely (sys#336 slices 1, 2);
- CI fails on an incompatible change to `orchestrator/schema/chat.cstack` or the AG-UI goldens without a version note (new ticket);
- backups that restore: passed on kind, never on a real deployment ([sys#151](https://github.com/vymalo/another-agentic-system/issues/151));
- **agent-team** (sys#377, ADR 0074), **A2UI v1.0** (sys#380, ADR 0075; built on mocks) and **push** (sys#384, ADR 0077), all holding this exit.
