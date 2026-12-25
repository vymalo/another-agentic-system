# Permissions: links, account, API keys

| Permission | What it lets the person do |
|---|---|
| `account.link` | Start the link of one's own external account, today GitHub (`startGithubLink`, [`links`](../people/links.md)). No scope. The chart's `user` and `admin` roles list it. Listing, completing and unlinking are not gated. Without a `links` section `startGithubLink` is 403 without the permission and 404 with it |
| `account.delete` | Erase **one's own** account ([`account`](../account/account.md), [ADR 0098](../../../architecture/09-architecture-decisions.md)). No scope. It never reaches another person's account: that is 404, an administrator's included. Without an `account.erase` section `deleteAccount` is 403 without the permission and 404 with it |
| `person.block` | Use the [kill switch](../../kill-switch.md): block a person, lift a block, list the blocks. It also reads the [safety stops](../../safety-stops.md). No scope. It gives nothing else of `admin`, and `admin` can use the switch without it. Without a `killSwitch` section the calls are 404 |
| `apikey.create` | Make an API key **of one's own** (`createApiKey`, [trusted components](../../trusted-components-v1/api-key-create.md), [ADR 0083](../../../architecture/09-architecture-decisions.md)). No scope. A key holds only permissions its maker holds when it is made, never `apikey.create`, `account.delete` or `tools.user.add`. Listing and revoking one's own keys need `thread.read` only, and a key can do neither. Accepted as `Authorization: Bearer ak_…` ([API keys](../../api-keys.md)) |
