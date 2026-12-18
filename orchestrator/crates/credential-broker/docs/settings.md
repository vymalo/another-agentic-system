# Broker settings

| Setting | Default (max) | Meaning |
|---|---|---|
| refresh margin | 30 s (10 min) | a token with less to live is refreshed at `lease` |
| lease TTL | 300 s (1 h) | longest lease; ends sooner with the token |
| flow TTL | 600 s (1 h) | how long a begun authorization may take (`OAuthStart::expires_at`) |
| request / connect timeout | 10 s / 5 s (60 s) | one request, the connection |
| max response bytes | 64 KiB (1 MiB) | longer is refused |
| client name | `another-agentic-system` | `client_name` of a dynamically registered client |
| client metadata URL | none | `https` URL (with a path) of the Client ID Metadata Document; unset skips that registration step |
