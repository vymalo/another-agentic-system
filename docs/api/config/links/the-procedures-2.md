# The orchestrator's configuration file: links (6 of 6)

[All parts](../links.md)

The browser comes back to a page of the client, not to a public route of the orchestrator. The client reads `code` and `state` and sends them to `completeGithubLink` with the person's own bearer. A person who is lured into completing a stranger's flow therefore completes nothing. A `state` that is unknown, used, ended or another person's is one answer, `unknown_flow`, and a state that was another person's is used up.

The refusals have these codes: `unknown_flow` (404), `account_taken` (409), `redirect_not_listed`, `no_refresh_token` and `authorization_refused` (422), `rate_limited` (429), and `provider_unavailable` or `links_unavailable` (503). A procedure's answer carries no `Retry-After`.

If GitHub cannot be reached, an unlink keeps the link and answers 503. With `force`, the link is removed here and `revokedAtGitHub` is `false`. The person can then remove the authorization at github.com.
