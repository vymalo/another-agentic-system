# The orchestrator's configuration file: links (5 of 6)

[All parts](../links.md)

```yaml
secrets:
  store: pg
  pg:
    keys: [{ id: k1, key: { file: /run/secrets/user-secrets-key } }]
    current: k1
links:
  github:
    clientId: Iv1.0123456789abcdef
    clientSecret: { file: /run/secrets/github-client-secret }
    redirectUris:
      - https://chat.example.com/settings/connections/github
```

#### The procedures

The links are served as [CrateStack procedures](../../chat-rpc.md), not as REST (the owner's decision of 2026-12-12). The REST paths below are the handlers behind them.

| Procedure | Handler | Needs | Does |
|---|---|---|---|
| `listMyLinks` | `GET /api/me/links` | a signed-in person | Reads the caller's own links. Nobody lists another person's |
| `startGithubLink` | `POST /api/me/links/github` | `account.link` | Takes `{redirectUri}`. Answers `{authorizeUrl, expiresAt}`. Ten a minute per person, in each process |
| `completeGithubLink` | `POST /api/me/links/github/complete` | the person who started | Takes `{code, state}`. Answers the link |
| `deleteGithubLink` | `DELETE /api/me/links/github[?force=true]` | a signed-in person | Revokes the authorization at GitHub, then removes the link. Answers `{revokedAtGitHub}` |
