# Who the person is (ADR 0064, slice 2)

Part of the [`orch-app` README](README.md). Erasing an account: [account erase](account-erase.md).

`AppConfig.identity` (`IdentitySettings`) holds the deployment's `IdentityPolicy` and, when linking is configured, a `LinkSource` (every `AccountLinks` store is one). `App::identity_grant` builds the `IdentityGrant` of a send. For an agent the policy names for `github`, it reads the person's link at the send. A store that cannot answer is `AgentError::Unavailable`: the send is retried and the person is never reported unlinked. With `links.github`, every role gives `IdentitySettings` the link rows. Tests: `tests/identity.rs`, `tests/ask_dispatch.rs`.

## Linking (slice 3)

`AppConfig.links` (`LinkSettings`) holds the flow behind the object-safe `LinkFlows` (every `LinkFlow` is one).

- `App::my_links` lists the caller's links and says `available: false` where nothing is linked.
- `App::start_link` needs `account.link` and is refused before the flow is asked.
- `App::complete_link` and `App::unlink` need no permission: what a person linked, they can always remove.
- A flow refusal is `AppError::Link`, class unchanged.
- `App::lease_github_token` hands a thread owner's GitHub token to the agent that runs the job, after checks (`tests/lease.rs`). Tests: `tests/links.rs`, over a double of the flow.
