# Issuing and checking the leaf

`current()` returns the held leaf when it is valid and outside the renewal margin. Otherwise it issues:

1. **Login.** The pod's service-account token is read from its file at each login, because the kubelet rotates it (default `/var/run/secrets/kubernetes.io/serviceaccount/token`). It is posted to `POST /v1/auth/<kubernetesMount>/login` with the configured role. That client token serves one signing.
2. **Key and request.** The adapter makes an ECDSA P-256 key is made in memory per issue. A CSR with no subject or names goes to `POST /v1/<pkiMount>/sign/<pkiRole>` with `uri_sans` the configured SPIFFE id, `ttl`, `format: pem`, `remove_roots_from_chain: true`. The PKI role puts the id in the leaf (`use_csr_sans=false`); a request cannot.
3. **The leaf is checked, and anything else fails closed.** The leaf must meet all of these:
   - It parses, and its public key is our CSR's.
   - Its extended key usage has `clientAuth` and not `serverAuth` or `anyExtendedKeyUsage`.
   - Its names are exactly one URI, the configured id.
   - It is valid now on the injected `Clock`, for longer than the renewal margin.
   - It is a leaf: not self-signed, no `cA`, no `keyCertSign`.
4. **The chain** presented is the leaf and the intermediates OpenBao sent: no root, each once, at most eight. A `null` or absent `ca_chain` falls back to `issuing_ca`.

No key, CSR, certificate or token is in a log, error or `Debug`. An error says a stage and a class, a log line a serial and an end of validity. The private key and tokens are wiped on drop (`zeroize`).
