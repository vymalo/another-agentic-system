# AG-UI binding: A person starts, sends and closes a session (13 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

`source` is `model` for a description the orchestrator had a model write (attributed to the orchestrator; at most once per job,
and only when the conversation has grown by `recompute.minNewMessages` messages since the last one) and `user` for a person's
(attributed to the person), which is final: the model never writes it again. The web shows it (built 2026-10-02, PR S19: [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a-threads-description)); `ui.showDescriptions`
(`GET /api/config`) can hide it there. Goldens: `description.events.json` (a model's description after the job's end, then a
person clearing it), `agui/description.agui.json` (what a live viewer reads for it) and `agui/connect-description.agui.json` (what a
viewer that connects after a person wrote one reads).
