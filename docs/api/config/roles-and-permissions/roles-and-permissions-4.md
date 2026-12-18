# The orchestrator's configuration file: Roles and permissions (4 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `thread.write` | Start a thread, send, answer, cancel, rename, describe, fork. Over the person's own threads |
| `thread.share` | Share one's own thread by a link, widen or narrow it, make a new link ([`sharing`](../sharing/every-key-continued.md#sharing), [ADR 0040](../../../architecture/09-architecture-decisions.md)). It takes no scope (the only thread a person can act on is their own). **Taking a link down is not gated by it**: the owner can always revoke, so a role that loses `thread.share` never leaves a link up that its owner cannot remove. Moot while `sharing.mode` is `disabled` |
