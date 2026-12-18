# API at a glance

| Item | What |
|---|---|
| `PlatformRegistry::new(PlatformConfig) -> Result<_, BuildError>` | implements `AgentRegistry`; reads nothing until the first `list` or `get`; installs the `rustls` crypto provider if none is installed. Cheap to clone |
| `PlatformConfig::new(url)`, `.with_token`, `.with_agent_token`, `.with_timeout`, `.with_max_age`, `.without_system_proxy` | `url`: an absolute `http(s)` URL with a host and no user name or password. `token`: the registry's bearer. `agent_token`: the bearer for every agent (`SecretString`s; empty is none). `timeout` 3 s. `max_age` 60 s. The environment's proxy is honoured unless turned off |
| `BuildError` | `BadUrl`, `BadToken("registry" \| "agent")`, `Http` (the TLS backend did not start) |
| `SOURCE` (`"platform"`), `PROFILE` | the source's name in `SourceStatus` and `RegistryError`; the contract's profile URI |
| `linkset::parse(&[u8]) -> Result<Document, Unreadable>` | the pure reader: `Document { items, skipped, malformed_audience }`; `Item { service, href, title, tags, audience }` |
| `freshness::policy(&CacheHeaders, cap) -> Policy` | the pure cache-header reader: `Policy { lifetime, validator }` |
