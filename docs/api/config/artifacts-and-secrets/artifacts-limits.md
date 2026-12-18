# Every key: artifact limits and fetchHosts

| Key | Type, default |
|---|---|
| `artifacts.maxFileBytes` | 1 to 268435456 (256 MiB), `10485760` (10 MiB). A larger file is not kept; the agent's artifact is logged without it, with "the file is too large to keep" |
| `artifacts.maxPerJobBytes` | 1 to 4294967296 (4 GiB), `104857600` (100 MiB). The bytes one job (one run of an agent) keeps; a job also keeps at most 50 files (not a key). A file over either is refused like one over `maxFileBytes` |
| `artifacts.fetchHosts` | hosts (`files.example.com`, `10.0.0.5:8080`: a name or address, a port optional and then the scheme's default; no scheme, path, wildcard or credentials), none. A `url` part of an agent's artifact on one of them is fetched by the worker and kept like a `raw` part; any other `url` stays a link. **The list is the SSRF control**: the fetch is `http(s)` only, follows no redirect, sends no credential, stops at `maxFileBytes` |
