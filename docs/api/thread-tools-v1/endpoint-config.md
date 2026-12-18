# Thread tools: endpoint configuration

Part of [the endpoint](endpoint.md).

| Variable | Meaning |
|---|---|
| `THREAD_TOOLS_SECRET` | The HMAC key, at least 32 bytes (`openssl rand -hex 32`). Never logged |
| `THREAD_TOOLS_SECRET_PREVIOUS` | The previous key, verify only |
| `THREAD_TOOLS_URL` | The base URL agents reach the orchestrator at, http or https |
| `THREAD_TOOLS_TOKEN_TTL_SECS` | Token life, default 7200, 60 to 86,400 |
| `THREAD_TOOLS_ALLOWED_HOSTS` | Accepted Host values; default the host (and port, if the URL names one) of `THREAD_TOOLS_URL`; a name without a port matches any port |

Exit 78 when the surface is mounted without a key; when the URL is set without a key or the reverse. When the previous key is set without a current one, equals it or is too short; and for a bad URL, lifetime or host.

The A2A adapter mints whenever the key and URL are set, so every role gets the same variables: workers mint and the control plane serves. Naming the surface therefore needs the key and URL in every role. A process that does not name it still reads them when set, because another replica serves.

[Trying it](fake-agent.md).
