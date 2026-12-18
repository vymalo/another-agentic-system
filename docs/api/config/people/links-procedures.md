# links: the procedures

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
      - https://chat.example.com/links
```

The web's page `/links` finishes the flow, so list `<origin>/links` as a redirect address.

The links are served as [CrateStack procedures](../../chat-rpc.md), not REST (the owner, 2026-12-12); the REST paths are the handlers behind them.

| Procedure | Handler | Needs | Does |
|---|---|---|---|
| `listMyLinks` | `GET /api/me/links` | a signed-in person | reads the caller's own links |
| `startGithubLink` | `POST /api/me/links/github` | `account.link` | takes `{redirectUri}`, answers `{authorizeUrl, expiresAt}`; ten a minute per person, per process |
| `completeGithubLink` | `POST /api/me/links/github/complete` | the person who started | takes `{code, state}`, answers the link |
| `deleteGithubLink` | `DELETE /api/me/links/github[?force=true]` | a signed-in person | revokes the authorization at GitHub, removes the link, answers `{revokedAtGitHub}` |
