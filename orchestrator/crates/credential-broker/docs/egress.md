# Egress

Only `http.rs` opens a connection, for every request (resource and authorization-server metadata, token, registration, revocation):

1. `EgressPolicy::check_url` judges the URL and the request goes to the normal form it returns. An address written in the URL is also judged by `check_resolved`.
2. A name is resolved once by the client's `dns_resolver` hook (`HostLookup`). `EgressPolicy::check_connection` (the verdict `orch-tools-mcp`'s client shares) judges the answer and hands the client only the passing addresses: the address judged is the address connected to. One refused address refuses the answer.
3. No redirect (`Policy::none()`), no environment proxy, a connect and a request timeout (the timeout covers the body: a body that drips is cut), at most 64 KiB read by default (checked against `Content-Length`, or as it arrives), `pool_max_idle_per_host(0)`.

The lists are the deployment's and change, so a stored grant's endpoints are judged again when used: a refresh under a stricter list is refused with nothing sent. A refusal is `Unavailable`; the operator's log gets `rule()` (never an address or URL) and the API finds it with `egress_refusal`.
