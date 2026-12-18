# Constants of the team presets


Also served as `teams` in `getConfig`. A client offers no preset when `teams` is absent.

| Name | Value | Meaning |
|---|---|---|
| `limit` | 50 | most presets one person holds, and the page size of `listTeams` |
| `minMembers`, `maxMembers` | 2, 8 | members of a team |
| `maxCharterBytes` | 4096 | longest `charter`, in UTF-8 bytes |
| `minMaxHandoffs`, `maxMaxHandoffs` | 6, 20 | range of `maxHandoffs`; `defaultMaxHandoffs` is what a client sends when the person picks none |
| `minPushTokens`, `maxPushTokens` | 4000, 100000 | range of `pushTokens`; `defaultPushTokens` likewise |
