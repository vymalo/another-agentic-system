# Every key: roles

| Key | Type, default | Meaning |
|---|---|---|
| `auth.roles` | map from a role name to `{ permissions, scope?, agents?, maxTier?, maxNetworkTier?, models? }`; absent: the built-in `user` and `admin`; given: it replaces both, and at least one role (`{}` is an error) | **Under `auth.mode: internal` it needs an `auth.defaultRole`** naming one (exit 78 naming both keys) |
| `auth.roles.<role>.permissions` | list of `agent.read`, `agent.invoke`, `thread.read`, `thread.write`, `thread.share`, `thread.delete`, `artifact.read`, `admin`, `tools.user.add`, `prompts.share`, `account.link`, `account.delete`, `apikey.create`; required, may be empty (a known role that grants nothing); none twice | [what each lets a person do](permissions.md) |
| `auth.roles.<role>.scope` | `own` \| `{ read: own, write: own }`; `own`. **`any` is refused** (exit 78, [ADR 0039](../../../architecture/09-architecture-decisions.md)); only with a role that holds `thread.read`, `thread.write` or `artifact.read` | kept for `version: 1` files |
| `auth.roles.<role>.agents` | list of agent ids and/or `"*"`; `["*"]`; only with a role that holds `agent.read` or `agent.invoke`; not empty | an agent id that no agent has matches nothing (roles are read before agents) |
| `auth.roles.<role>.maxTier` | `plan` \| `edits` \| `auto` \| `bypass`; none (no cap) | see [the cap](access-tier-cap.md) |
| `auth.roles.<role>.maxNetworkTier` | `offline` \| `allow-list` \| `open`; none (no cap) | see [the cap](network-tier-cap.md) |
| `auth.roles.<role>.models` | list of ids of [`modelRelay.models`](../agents/model-relay.md); all; not empty; only with a role that holds `agent.invoke` | the models a person may use and pick through the relay. Several roles add up. An id the relay does not serve is exit 78 |
