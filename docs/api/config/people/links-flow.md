# links: the flow and its refusals

The browser comes back to a page of the client, not a public route of the orchestrator. The client reads `code` and `state` and sends them to `completeGithubLink` with the person's own bearer. So a person lured into completing a stranger's flow completes nothing. A `state` that is unknown, used, ended or another person's is one answer, `unknown_flow`, and one that was another person's is used up.

Refusals: `unknown_flow` (404), `account_taken` (409), `redirect_not_listed`, `no_refresh_token`, `authorization_refused` (422), `rate_limited` (429), `provider_unavailable`, `links_unavailable` (503). No `Retry-After` on a procedure's answer. If GitHub cannot be reached an unlink keeps the link and answers 503. With `force` the link is removed here and `revokedAtGitHub` is `false` (the person can then remove the authorization at github.com).
