# Egress

Only `http.rs` opens a connection, for every request (resource and authorization-server metadata, token, registration, revocation):

1. `EgressPolicy::check_url` judges the URL and the request goes to the normal form it returns. An address written in the URL is also judged by `check_resolved`.
2. A name is resolved once by the client's `dns_resolver` hook (`HostLookup`). `EgressPolicy::check_connection` (the verdict `orch-tools-mcp`'s client shares) judges the answer and hands the client only the passing addresses: the address judged is the address connected to. One refused address refuses the answer.
3. No redirect (`Policy::none()`), no environment proxy, `pool_max_idle_per_host(0)`. A connect and a request timeout apply, and the timeout covers the body, so a body that drips is cut. At most 64 KiB is read by default, checked against `Content-Length` or as it arrives.

The lists are the deployment's and change, so a stored grant's endpoints are judged again when used. A refresh under a stricter list is refused with nothing sent. A refusal is `Unavailable`. The operator's log gets `rule()` (never an address or URL) and the API finds it with `egress_refusal`.
